use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const DOWNLOAD_RUN: u8 = 0;
pub const DOWNLOAD_PAUSE: u8 = 1;
pub const DOWNLOAD_STOP: u8 = 2;
pub const DOWNLOAD_CANCEL: u8 = 3;

pub const RESTART_NO_RANGE: &str = "no_range";
pub const RESTART_SIZE_MISMATCH: &str = "size_mismatch";

/// What a download took from disk when it started again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumeInfo {
    /// Bytes already on disk that this download kept.
    #[serde(default)]
    pub from_bytes: u64,
    /// Files that had to start again from the beginning.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub restarts: Vec<RestartedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestartedFile {
    pub file: String,
    pub reason: String,
}

#[derive(Default)]
struct ResumeState {
    pending: HashMap<PathBuf, u64>,
    info: ResumeInfo,
    grouped: bool,
}

#[derive(Clone, Default)]
pub struct DownloadControl {
    signal: Arc<AtomicU8>,
    bytes: Arc<AtomicU64>,
    total: Arc<AtomicU64>,
    resume: Arc<Mutex<ResumeState>>,
}

impl DownloadControl {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn request(&self, signal: u8) {
        self.signal.store(signal, Ordering::SeqCst);
    }

    pub fn signal(&self) -> u8 {
        self.signal.load(Ordering::SeqCst)
    }

    pub fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::SeqCst)
    }

    pub fn total(&self) -> u64 {
        self.total.load(Ordering::SeqCst)
    }

    pub fn set_bytes(&self, bytes: u64) {
        self.bytes.store(bytes, Ordering::SeqCst);
    }

    pub fn add_bytes(&self, bytes: u64) {
        self.bytes.fetch_add(bytes, Ordering::SeqCst);
    }

    pub fn set_total(&self, total: u64) {
        self.total.store(total, Ordering::SeqCst);
    }

    fn state(&self) -> MutexGuard<'_, ResumeState> {
        self.resume
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Counts the bytes already saved for a file before its transfer starts.
    pub fn expect_resume(&self, dest: &Path) {
        let saved = saved_bytes(dest);
        if saved == 0 {
            return;
        }
        let mut state = self.state();
        if state.pending.contains_key(dest) {
            return;
        }
        state.pending.insert(dest.to_path_buf(), saved);
        state.info.from_bytes += saved;
        self.add_bytes(saved);
    }

    /// Counts a file that an earlier attempt finished.
    pub fn keep_saved(&self, bytes: u64) {
        self.note_kept(bytes);
        self.add_bytes(bytes);
    }

    /// Reports already counted bytes as kept from an earlier attempt.
    pub fn note_kept(&self, bytes: u64) {
        self.state().info.from_bytes += bytes;
    }

    /// Starts counting a model made of several files once, so one file's size is not the total.
    pub fn begin_model(&self) -> bool {
        !std::mem::replace(&mut self.state().grouped, true)
    }

    pub fn resume_info(&self) -> Option<ResumeInfo> {
        let info = self.state().info.clone();
        (info.from_bytes > 0 || !info.restarts.is_empty()).then_some(info)
    }

    pub fn clear_resume(&self) {
        let mut state = self.state();
        state.pending.clear();
        state.info = ResumeInfo::default();
    }

    fn take_pending(&self, dest: &Path) -> u64 {
        let mut state = self.state();
        let taken = state.pending.remove(dest).unwrap_or(0);
        state.info.from_bytes = state.info.from_bytes.saturating_sub(taken);
        self.bytes
            .fetch_sub(taken.min(self.bytes()), Ordering::SeqCst);
        taken
    }

    fn note_restart(&self, dest: &Path, reason: &str) {
        self.state().info.restarts.push(RestartedFile {
            file: dest
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            reason: reason.into(),
        });
    }

    pub fn check(&self) -> Result<()> {
        match self.signal() {
            DOWNLOAD_PAUSE => Err(Error::msg("download paused")),
            DOWNLOAD_STOP => Err(Error::msg("download stopped")),
            DOWNLOAD_CANCEL => Err(Error::msg("download cancelled")),
            _ => Ok(()),
        }
    }
}

pub fn download_interrupted(error: &Error) -> bool {
    let text = error.to_string();
    text.contains("download paused")
        || text.contains("download stopped")
        || text.contains("download cancelled")
}

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Keeps the whole file name, so `tokenizer.json` and `tokenizer.model` never share a partial file.
pub fn part_path(dest: &Path) -> PathBuf {
    suffixed(dest, ".part")
}

/// Where earlier versions kept a partial file.
pub fn legacy_part_path(dest: &Path) -> PathBuf {
    dest.with_extension("part")
}

pub fn adopt_legacy_part(dest: &Path) {
    let legacy = legacy_part_path(dest);
    let current = part_path(dest);
    if legacy != dest && legacy.is_file() && !current.exists() {
        let _ = std::fs::rename(legacy, current);
    }
}

fn meta_path(dest: &Path) -> PathBuf {
    suffixed(dest, ".part.json")
}

pub fn saved_bytes(dest: &Path) -> u64 {
    std::fs::metadata(part_path(dest))
        .map(|meta| meta.len())
        .unwrap_or(0)
}

pub fn discard_partial(dest: &Path) {
    let _ = std::fs::remove_file(part_path(dest));
    let _ = std::fs::remove_file(meta_path(dest));
}

#[derive(Debug, Serialize, Deserialize)]
struct PartMeta {
    url: String,
    total: u64,
}

fn read_meta(dest: &Path) -> Option<PartMeta> {
    let text = std::fs::read_to_string(meta_path(dest)).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_meta(dest: &Path, url: &str, total: u64) {
    let meta = PartMeta {
        url: url.to_string(),
        total,
    };
    if let Ok(text) = serde_json::to_string(&meta) {
        let _ = std::fs::write(meta_path(dest), text);
    }
}

pub trait Downloader: Send + Sync {
    fn download(&self, url: &str, dest: &Path) -> Result<u64>;

    fn download_with(
        &self,
        url: &str,
        dest: &Path,
        control: Option<&DownloadControl>,
    ) -> Result<u64> {
        if let Some(control) = control {
            control.check()?;
            control.take_pending(dest);
        }
        let size = self.download(url, dest)?;
        if let Some(control) = control {
            control.add_bytes(size);
            control.check()?;
        }
        Ok(size)
    }

    fn get_text(&self, url: &str) -> Result<String> {
        let _ = url;
        Err(Error::msg("this downloader cannot fetch text"))
    }

    fn get_text_with_header(&self, url: &str, header: &str, value: &str) -> Result<String> {
        let _ = (header, value);
        self.get_text(url)
    }

    /// Reads at most the first `length` bytes of a file.
    fn get_prefix(&self, url: &str, length: u64) -> Result<Vec<u8>> {
        let _ = (url, length);
        Err(Error::msg("this downloader cannot fetch file prefixes"))
    }
}

pub struct HttpDownloader;

fn request_file(
    client: &reqwest::blocking::Client,
    url: &str,
    offset: u64,
) -> Result<reqwest::blocking::Response> {
    let mut request = client.get(url);
    if offset > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
    }
    request.send().map_err(|err| Error::Http(err.to_string()))
}

fn check_status(response: &reqwest::blocking::Response, url: &str) -> Result<()> {
    let status = response.status();
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::Http(format!(
            "download failed for {url}: HTTP {status}"
        )))
    }
}

// Reserve space on the destination volume for the OS, database journals and other apps.
fn check_space(free: u64, remaining: u64) -> Result<()> {
    if free.saturating_sub(remaining) < 2 * crate::resources::GIB {
        return Err(Error::msg("Not enough disk space for this download. Free space to leave at least 2 GB available, then resume."));
    }
    Ok(())
}

fn check_volume(dest: &Path, remaining: u64) -> Result<()> {
    let dir = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    #[cfg(unix)]
    if let Ok(stats) = rustix::fs::statvfs(dir) {
        check_space(stats.f_bavail.saturating_mul(stats.f_frsize), remaining)?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let path: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut free = 0u64;
        // SAFETY: path is terminated, free is writable and the other outputs are optional.
        if unsafe {
            windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                path.as_ptr(),
                &mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } != 0
        {
            check_space(free, remaining)?;
        }
    }
    Ok(())
}

impl Downloader for HttpDownloader {
    fn download(&self, url: &str, dest: &Path) -> Result<u64> {
        self.download_with(url, dest, None)
    }

    fn download_with(
        &self,
        url: &str,
        dest: &Path,
        control: Option<&DownloadControl>,
    ) -> Result<u64> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if let Some(control) = control {
            control.check()?;
            control.expect_resume(dest);
        }
        let tmp = part_path(dest);
        let mut offset = saved_bytes(dest);
        let saved = if offset > 0 { read_meta(dest) } else { None };
        let client = reqwest::blocking::Client::builder()
            .user_agent("storyloom/0.1")
            .timeout(std::time::Duration::from_secs(6 * 60 * 60))
            .redirect(reqwest::redirect::Policy::limited(10))
            .build()
            .map_err(|err| Error::Http(err.to_string()))?;
        let mut restart = None;
        let mut response = if saved.as_ref().is_some_and(|meta| meta.url != url) {
            restart = Some(RESTART_SIZE_MISMATCH);
            request_file(&client, url, 0)?
        } else {
            let response = request_file(&client, url, offset)?;
            if offset == 0 {
                response
            } else {
                let expected = saved.as_ref().map(|meta| meta.total).unwrap_or(0);
                match response.status().as_u16() {
                    206 if range_fits(&response, offset, expected) => response,
                    416 if expected == offset && content_total(&response, 0) == offset => {
                        if let Some(control) = control {
                            control.take_pending(dest);
                            control.keep_saved(offset);
                        }
                        std::fs::rename(&tmp, dest)?;
                        let _ = std::fs::remove_file(meta_path(dest));
                        return Ok(offset);
                    }
                    206 | 416 => {
                        restart = Some(RESTART_SIZE_MISMATCH);
                        drop(response);
                        request_file(&client, url, 0)?
                    }
                    200..=299 => {
                        restart = Some(RESTART_NO_RANGE);
                        response
                    }
                    _ => response,
                }
            }
        };
        check_status(&response, url)?;
        if let Some(reason) = restart {
            offset = 0;
            if let Some(control) = control {
                control.take_pending(dest);
                control.note_restart(dest, reason);
            }
        } else if let Some(control) = control {
            control.take_pending(dest);
            control.keep_saved(offset);
        }
        let total = content_total(&response, offset);
        check_volume(dest, total.saturating_sub(offset))?;
        let mut next_space_check = offset.saturating_add(64 * 1024 * 1024);
        let mut file = if offset > 0 {
            std::fs::OpenOptions::new().append(true).open(&tmp)?
        } else {
            std::fs::File::create(&tmp)?
        };
        write_meta(dest, url, total);
        if let Some(control) = control {
            if control.total() == 0 && total > 0 && !control.state().grouped {
                control.set_total(total);
            }
        }
        let mut buffer = [0_u8; 64 * 1024];
        let mut written = offset;
        loop {
            if let Some(control) = control {
                if let Err(error) = control.check() {
                    file.flush()?;
                    if control.signal() == DOWNLOAD_CANCEL {
                        drop(file);
                        discard_partial(dest);
                    }
                    return Err(error);
                }
            }
            let n = response
                .read(&mut buffer)
                .map_err(|err| Error::Http(err.to_string()))?;
            if n == 0 {
                break;
            }
            if written >= next_space_check {
                check_volume(dest, total.saturating_sub(written))?;
                next_space_check = written.saturating_add(64 * 1024 * 1024);
            }
            file.write_all(&buffer[..n])?;
            written += n as u64;
            if let Some(control) = control {
                control.add_bytes(n as u64);
            }
        }
        file.flush()?;
        drop(file);
        if written < total {
            return Err(Error::Http(format!(
                "download for {url} ended at {written} of {total} bytes"
            )));
        }
        std::fs::rename(&tmp, dest)?;
        let _ = std::fs::remove_file(meta_path(dest));
        Ok(written)
    }

    fn get_text(&self, url: &str) -> Result<String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent("storyloom/0.1")
            .timeout(std::time::Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::limited(10))
            .build()
            .map_err(|err| Error::Http(err.to_string()))?;
        let response = client
            .get(url)
            .send()
            .map_err(|err| Error::Http(err.to_string()))?;
        if !response.status().is_success() {
            return Err(Error::Http(format!(
                "request failed for {url}: HTTP {}",
                response.status()
            )));
        }
        response.text().map_err(|err| Error::Http(err.to_string()))
    }

    fn get_text_with_header(&self, url: &str, header: &str, value: &str) -> Result<String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent("storyloom/0.1")
            .timeout(std::time::Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::limited(10))
            .build()
            .map_err(|err| Error::Http(err.to_string()))?;
        let response = client
            .get(url)
            .header(header, value)
            .send()
            .map_err(|err| Error::Http(err.to_string()))?;
        if !response.status().is_success() {
            return Err(Error::Http(format!(
                "request failed for {url}: HTTP {}",
                response.status()
            )));
        }
        response.text().map_err(|err| Error::Http(err.to_string()))
    }

    fn get_prefix(&self, url: &str, length: u64) -> Result<Vec<u8>> {
        let client = reqwest::blocking::Client::builder()
            .user_agent("storyloom/0.1")
            .timeout(std::time::Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::limited(10))
            .build()
            .map_err(|err| Error::Http(err.to_string()))?;
        let response = client
            .get(url)
            .header(
                reqwest::header::RANGE,
                format!("bytes=0-{}", length.saturating_sub(1)),
            )
            .send()
            .map_err(|err| Error::Http(err.to_string()))?;
        check_status(&response, url)?;
        let mut bytes = Vec::new();
        response.take(length).read_to_end(&mut bytes)?;
        Ok(bytes)
    }
}

fn header_length(response: &reqwest::blocking::Response) -> Option<u64> {
    response
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.parse::<u64>().ok())
}

/// A partial response must start where the saved file ends and run to the end of the expected file.
fn range_fits(response: &reqwest::blocking::Response, offset: u64, expected: u64) -> bool {
    let parsed = response
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.trim().strip_prefix("bytes "))
        .and_then(|range| {
            let (span, total) = range.split_once('/')?;
            let (start, end) = span.split_once('-')?;
            Some((
                start.parse::<u64>().ok()?,
                end.parse::<u64>().ok()?,
                total.parse::<u64>().ok()?,
            ))
        });
    let Some((start, end, total)) = parsed else {
        return false;
    };
    start == offset
        && total > offset
        && end.checked_add(1) == Some(total)
        && (expected == 0 || expected == total)
        && header_length(response).map_or(true, |length| length == total - offset)
}

fn content_total(response: &reqwest::blocking::Response, offset: u64) -> u64 {
    if let Some(value) = response.headers().get(reqwest::header::CONTENT_RANGE) {
        if let Ok(text) = value.to_str() {
            if let Some(total) = text
                .rsplit('/')
                .next()
                .and_then(|part| part.parse::<u64>().ok())
            {
                return total;
            }
        }
    }
    header_length(response)
        .map(|length| length + offset)
        .unwrap_or(0)
}

pub fn extract_archive(archive: &Path, dest: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dest)?;
    let name = archive
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        extract_tar_gz(archive, dest)?;
    } else if name.ends_with(".zip") {
        extract_zip(archive, dest)?;
    } else {
        return Err(Error::Unsupported(format!(
            "unsupported archive: {}",
            archive.display()
        )));
    }
    Ok(dest.to_path_buf())
}

fn extract_tar_gz(archive: &Path, dest: &Path) -> Result<()> {
    let file = std::fs::File::open(archive)?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut tar = tar::Archive::new(decoder);
    tar.unpack(dest)?;
    Ok(())
}

fn extract_zip(archive: &Path, dest: &Path) -> Result<()> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|err| Error::msg(err.to_string()))?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|err| Error::msg(err.to_string()))?;
        let enclosed = entry
            .enclosed_name()
            .ok_or_else(|| Error::msg("zip entry escaped destination"))?
            .to_path_buf();
        let out = dest.join(enclosed);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut outfile = std::fs::File::create(&out)?;
        std::io::copy(&mut entry, &mut outfile)?;
    }
    Ok(())
}

pub fn find_file(root: &Path, names: &[&str]) -> Result<PathBuf> {
    fn walk(dir: &Path, wanted: &str) -> Option<PathBuf> {
        let entries = std::fs::read_dir(dir).ok()?;
        let mut children = Vec::new();
        for entry in entries.flatten() {
            children.push(entry.path());
        }
        children.sort();
        for path in children {
            if path.is_dir() {
                if let Some(found) = walk(&path, wanted) {
                    return Some(found);
                }
            } else if path.file_name().and_then(|v| v.to_str()) == Some(wanted) {
                return Some(path);
            }
        }
        None
    }
    for name in names {
        if let Some(found) = walk(root, name) {
            return Ok(found);
        }
        #[cfg(windows)]
        {
            let lower = name.to_ascii_lowercase();
            if !lower.ends_with(".exe") && !lower.ends_with(".cmd") && !lower.ends_with(".bat") {
                for extension in ["exe", "cmd", "bat"] {
                    let candidate = format!("{name}.{extension}");
                    if let Some(found) = walk(root, &candidate) {
                        return Ok(found);
                    }
                }
            }
        }
    }
    Err(Error::NotFound(
        root.join(names.first().copied().unwrap_or("file")),
    ))
}

pub fn clear_macos_quarantine(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("xattr")
            .args(["-cr", &path.to_string_lossy()])
            .status()?;
        if !status.success() {
            return Err(Error::msg(format!(
                "failed to clear quarantine on {}",
                path.display()
            )));
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod test_server {
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    pub(crate) struct FileServer {
        pub(crate) base: String,
        pub(crate) requests: Arc<Mutex<Vec<(String, u64)>>>,
        pub(crate) cut_after: Arc<Mutex<Option<usize>>>,
    }

    /// Serves files by path, honours Range headers and can drop a connection early.
    pub(crate) fn serve_files(files: HashMap<String, Vec<u8>>) -> FileServer {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let cut_after = Arc::new(Mutex::new(None));
        let log = requests.clone();
        let cut = cut_after.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut buf = [0_u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                let path = request.split_whitespace().nth(1).unwrap_or("/");
                let path = path.trim_start_matches('/').to_string();
                let start = request
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("range: bytes=")
                            .and_then(|rest| rest.trim_end_matches('-').parse::<u64>().ok())
                    })
                    .unwrap_or(0);
                log.lock().unwrap().push((path.clone(), start));
                let Some(body) = files.get(&path) else {
                    let _ = stream.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                };
                let size = body.len() as u64;
                if start >= size {
                    let header = format!("HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{size}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    let _ = stream.write_all(header.as_bytes());
                    continue;
                }
                let slice = &body[start as usize..];
                let header = if start > 0 {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{}/{size}\r\nConnection: close\r\n\r\n",
                        slice.len(),
                        size - 1
                    )
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"
                    )
                };
                let _ = stream.write_all(header.as_bytes());
                let limit = {
                    let mut cut = cut.lock().unwrap();
                    match *cut {
                        Some(limit) if slice.len() > limit => cut.take().unwrap(),
                        _ => slice.len(),
                    }
                };
                let _ = stream.write_all(&slice[..limit]);
            }
        });
        FileServer {
            base,
            requests,
            cut_after,
        }
    }

    /// Answers each connection with the next raw response.
    pub(crate) fn serve_raw(responses: Vec<String>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file.bin", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0_u8; 4096];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(response.as_bytes());
            }
        });
        url
    }
}

#[cfg(test)]
mod tests {
    use super::test_server::{serve_files, serve_raw};
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;
    use tar::Builder;
    use tempfile::tempdir;

    #[test]
    fn extracts_tar_gz_and_finds_binary() {
        let dir = tempdir().unwrap();
        let archive = dir.path().join("runner.tar.gz");
        {
            let file = std::fs::File::create(&archive).unwrap();
            let encoder = GzEncoder::new(file, Compression::default());
            let mut builder = Builder::new(encoder);
            let mut header = tar::Header::new_gnu();
            let data = b"fake-cli";
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder
                .append_data(&mut header, "pkg/llama-completion", &data[..])
                .unwrap();
            builder.finish().unwrap();
        }
        let dest = dir.path().join("out");
        extract_archive(&archive, &dest).unwrap();
        let found = find_file(&dest, &["llama-completion", "llama-cli"]).unwrap();
        assert!(found.ends_with("llama-completion"));
        std::fs::write(dest.join("pkg/llama-cli"), b"cli").unwrap();
        let preferred = find_file(&dest, &["llama-completion", "llama-cli"]).unwrap();
        assert!(preferred.ends_with("llama-completion"));
        assert_eq!(std::fs::read(&found).unwrap(), b"fake-cli");
    }

    #[test]
    fn extracts_zip_and_rejects_unknown_archive() {
        let dir = tempdir().unwrap();
        let archive = dir.path().join("runner.zip");
        {
            let file = std::fs::File::create(&archive).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("llama-cli", options).unwrap();
            zip.write_all(b"cli").unwrap();
            zip.finish().unwrap();
        }
        let dest = dir.path().join("zip-out");
        extract_archive(&archive, &dest).unwrap();
        assert_eq!(
            std::fs::read(find_file(&dest, &["llama-cli"]).unwrap()).unwrap(),
            b"cli"
        );
        let bad = dir.path().join("notes.txt");
        std::fs::write(&bad, b"nope").unwrap();
        assert!(extract_archive(&bad, &dir.path().join("bad")).is_err());
        assert!(find_file(dir.path(), &["missing-bin"]).is_err());
    }

    #[test]
    fn clear_quarantine_succeeds_on_temp_dir() {
        let dir = tempdir().unwrap();
        clear_macos_quarantine(dir.path()).unwrap();
    }

    #[test]
    fn disk_checks_leave_room_for_the_database() {
        let gb = crate::resources::GIB;
        assert!(check_space(5 * gb, 3 * gb).is_ok());
        assert!(check_space(5 * gb, 4 * gb).is_err());
        assert!(check_space(gb, 0).is_err());
        assert!(check_space(gb, u64::MAX).is_err());
    }

    #[test]
    fn http_downloader_rejects_bad_url() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("file.bin");
        let err = HttpDownloader
            .download("http://127.0.0.1:1/missing", &dest)
            .unwrap_err();
        assert!(err.to_string().contains("http") || err.to_string().contains("error"));
    }

    fn serve_once(status: &str, body: &'static [u8]) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let status = status.to_string();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0_u8; 1024];
            let _ = std::io::Read::read(&mut stream, &mut buf);
            let header = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = std::io::Write::write_all(&mut stream, header.as_bytes());
            let _ = std::io::Write::write_all(&mut stream, body);
        });
        format!("http://{addr}/file.bin")
    }

    #[test]
    fn http_downloader_writes_successful_body() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("nested/file.bin");
        let url = serve_once("200 OK", b"hello-download");
        let size = HttpDownloader.download(&url, &dest).unwrap();
        assert_eq!(size, 14);
        assert_eq!(std::fs::read(&dest).unwrap(), b"hello-download");
    }

    #[test]
    fn http_downloader_rejects_http_error_status() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("file.bin");
        let url = serve_once("404 Not Found", b"missing");
        let err = HttpDownloader.download(&url, &dest).unwrap_err();
        assert!(err.to_string().contains("404"));
        let text_url = serve_once("404 Not Found", b"missing");
        let text_err = HttpDownloader.get_text(&text_url).unwrap_err();
        assert!(text_err.to_string().contains("404"));
    }

    fn serve_range(body: &'static [u8]) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for _ in 0..4 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0_u8; 2048];
                let n = std::io::Read::read(&mut stream, &mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]);
                let start = request
                    .lines()
                    .find_map(|line| {
                        let line = line.trim();
                        line.to_ascii_lowercase()
                            .strip_prefix("range: bytes=")
                            .and_then(|rest| rest.split('-').next())
                            .and_then(|value| value.parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                if start >= body.len() {
                    let header = "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    let _ = std::io::Write::write_all(&mut stream, header.as_bytes());
                    continue;
                }
                let slice = &body[start..];
                let header = if start > 0 {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                        slice.len(),
                        start,
                        body.len() - 1,
                        body.len()
                    )
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                };
                let _ = std::io::Write::write_all(&mut stream, header.as_bytes());
                let _ = std::io::Write::write_all(&mut stream, slice);
            }
        });
        format!("http://{addr}/file.bin")
    }

    fn serve_slow(body: &'static [u8]) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0_u8; 1024];
            let _ = std::io::Read::read(&mut stream, &mut buf);
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = std::io::Write::write_all(&mut stream, header.as_bytes());
            for chunk in body.chunks(8) {
                if std::io::Write::write_all(&mut stream, chunk).is_err() {
                    break;
                }
                let _ = std::io::Write::flush(&mut stream);
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
        });
        format!("http://{addr}/file.bin")
    }

    #[test]
    fn http_downloader_resumes_a_partial_file() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("file.bin");
        std::fs::write(part_path(&dest), b"hello-").unwrap();
        let url = serve_range(b"hello-download");
        let size = HttpDownloader.download(&url, &dest).unwrap();
        assert_eq!(size, 14);
        assert_eq!(std::fs::read(&dest).unwrap(), b"hello-download");
        assert!(!part_path(&dest).exists());
    }

    #[test]
    fn partial_files_have_their_own_names() {
        let dir = tempdir().unwrap();
        let json = dir.path().join("tokenizer.json");
        let model = dir.path().join("tokenizer.model");
        assert_ne!(part_path(&json), part_path(&model));
        std::fs::write(legacy_part_path(&json), b"old").unwrap();
        adopt_legacy_part(&json);
        assert_eq!(saved_bytes(&json), 3);
        adopt_legacy_part(&part_path(&model));
        discard_partial(&json);
        assert_eq!(saved_bytes(&json), 0);
    }

    #[test]
    fn a_failed_download_resumes_from_the_saved_bytes() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("nested/model.bin");
        let body = b"0123456789abcdef".to_vec();
        let server = serve_files(HashMap::from([("nested/model.bin".into(), body.clone())]));
        let url = format!("{}/nested/model.bin", server.base);
        *server.cut_after.lock().unwrap() = Some(6);
        assert!(HttpDownloader.download(&url, &dest).is_err());
        assert_eq!(saved_bytes(&dest), 6);
        assert!(meta_path(&dest).is_file());

        let control = DownloadControl::new();
        control.expect_resume(&dest);
        control.expect_resume(&dest);
        assert_eq!(control.bytes(), 6);
        assert_eq!(
            HttpDownloader
                .download_with(&url, &dest, Some(&control))
                .unwrap(),
            16
        );
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert_eq!(server.requests.lock().unwrap()[1].1, 6);
        assert_eq!(control.bytes(), 16);
        assert_eq!(control.total(), 16);
        assert_eq!(control.resume_info().unwrap().from_bytes, 6);
        assert!(!meta_path(&dest).exists());

        write_meta(&dest, &url, 16);
        std::fs::write(part_path(&dest), &body).unwrap();
        std::fs::remove_file(&dest).unwrap();
        let full = DownloadControl::new();
        assert_eq!(
            HttpDownloader
                .download_with(&url, &dest, Some(&full))
                .unwrap(),
            16
        );
        assert_eq!(full.bytes(), 16);
        assert_eq!(std::fs::read(&dest).unwrap(), body);
    }

    #[test]
    fn a_partial_file_that_cannot_continue_starts_again() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("model.bin");
        let attempt = |url: &str| {
            let control = DownloadControl::new();
            HttpDownloader
                .download_with(url, &dest, Some(&control))
                .unwrap();
            let info = control.resume_info().unwrap();
            assert_eq!(info.from_bytes, 0);
            assert_eq!(info.restarts[0].file, "model.bin");
            assert_eq!(control.bytes(), std::fs::metadata(&dest).unwrap().len());
            info.restarts[0].reason.clone()
        };

        std::fs::write(part_path(&dest), b"hel").unwrap();
        assert_eq!(attempt(&serve_once("200 OK", b"hello")), RESTART_NO_RANGE);
        assert_eq!(std::fs::read(&dest).unwrap(), b"hello");

        let server = serve_files(HashMap::from([("model.bin".into(), b"hello".to_vec())]));
        let url = format!("{}/model.bin", server.base);
        std::fs::write(part_path(&dest), b"he").unwrap();
        write_meta(&dest, &url, 99);
        assert_eq!(attempt(&url), RESTART_SIZE_MISMATCH);

        std::fs::write(part_path(&dest), b"far-too-long").unwrap();
        assert_eq!(attempt(&url), RESTART_SIZE_MISMATCH);

        std::fs::write(part_path(&dest), b"he").unwrap();
        write_meta(&dest, "http://elsewhere/model.bin", 5);
        assert_eq!(attempt(&url), RESTART_SIZE_MISMATCH);
        assert_eq!(std::fs::read(&dest).unwrap(), b"hello");

        std::fs::write(part_path(&dest), b"he").unwrap();
        let odd = serve_raw(vec![
            "HTTP/1.1 206 Partial Content\r\nContent-Length: 1\r\nConnection: close\r\n\r\nx"
                .into(),
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello".into(),
        ]);
        assert_eq!(attempt(&odd), RESTART_SIZE_MISMATCH);

        std::fs::write(part_path(&dest), b"he").unwrap();
        let missing = format!("{}/missing.bin", server.base);
        assert!(HttpDownloader.download(&missing, &dest).is_err());
        assert_eq!(saved_bytes(&dest), 2);
    }

    #[test]
    fn a_download_that_ends_short_keeps_its_bytes() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("short.bin");
        std::fs::write(part_path(&dest), b"he").unwrap();
        let short = serve_raw(vec![
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 2-4/5\r\nConnection: close\r\n\r\nl".into(),
        ]);
        let err = HttpDownloader.download(&short, &dest).unwrap_err();
        assert!(err.to_string().contains("ended at 3 of 5"));
        assert_eq!(saved_bytes(&dest), 3);
    }

    #[test]
    fn http_downloader_pause_keeps_the_partial_file() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("slow.bin");
        let url = serve_slow(b"abcdefghijklmnopqrstuvwxyz0123456789");
        let control = DownloadControl::new();
        let worker = {
            let url = url.clone();
            let dest = dest.clone();
            let control = control.clone();
            std::thread::spawn(move || HttpDownloader.download_with(&url, &dest, Some(&control)))
        };
        std::thread::sleep(std::time::Duration::from_millis(120));
        control.request(DOWNLOAD_PAUSE);
        let err = worker.join().unwrap().unwrap_err();
        assert!(err.to_string().contains("download paused"));
        assert!(part_path(&dest).is_file());
        assert!(!dest.exists());
        assert!(control.bytes() > 0);
    }

    #[test]
    fn http_downloader_cancel_removes_the_partial_file() {
        let dir = tempdir().unwrap();
        let dest = dir.path().join("slow.bin");
        let url = serve_slow(b"abcdefghijklmnopqrstuvwxyz0123456789");
        let control = DownloadControl::new();
        let worker = {
            let url = url.clone();
            let dest = dest.clone();
            let control = control.clone();
            std::thread::spawn(move || HttpDownloader.download_with(&url, &dest, Some(&control)))
        };
        std::thread::sleep(std::time::Duration::from_millis(120));
        control.request(DOWNLOAD_CANCEL);
        let err = worker.join().unwrap().unwrap_err();
        assert!(err.to_string().contains("download cancelled"));
        assert!(!part_path(&dest).exists());
        assert!(!dest.exists());
    }

    #[test]
    fn http_downloader_reads_text() {
        let url = serve_once("200 OK", b"{\"ok\":true}");
        assert_eq!(HttpDownloader.get_text(&url).unwrap(), "{\"ok\":true}");
        assert!(HttpDownloader
            .get_text("http://127.0.0.1:1/missing")
            .is_err());
    }

    #[test]
    fn reads_only_a_file_prefix() {
        let server = serve_files(HashMap::from([("head".into(), b"GGUF-rest".to_vec())]));
        let url = format!("{}/head", server.base);
        assert_eq!(HttpDownloader.get_prefix(&url, 4).unwrap(), b"GGUF");
        assert!(HttpDownloader
            .get_prefix(&format!("{}/none", server.base), 4)
            .is_err());
        assert!(HttpDownloader.get_prefix("not a url", 4).is_err());
    }

    #[test]
    fn extracts_zip_directories() {
        let dir = tempdir().unwrap();
        let archive = dir.path().join("dirs.zip");
        {
            let file = std::fs::File::create(&archive).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip.add_directory("pkg/", options).unwrap();
            zip.start_file("pkg/llama-cli", options).unwrap();
            zip.write_all(b"cli").unwrap();
            zip.finish().unwrap();
        }
        let dest = dir.path().join("zip-dirs");
        extract_archive(&archive, &dest).unwrap();
        assert!(dest.join("pkg").is_dir());
        assert_eq!(std::fs::read(dest.join("pkg/llama-cli")).unwrap(), b"cli");
    }
}

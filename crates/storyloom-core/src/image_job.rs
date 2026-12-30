use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::paths::AppPaths;
use crate::runners::{clear_stop, request_stop, CancelCheck, ProcessOutput};

pub const IMAGE_STOPPED: &str = "image generation stopped";

static ACTIVE: Mutex<Option<HashMap<PathBuf, usize>>> = Mutex::new(None);
static PROGRESS: Mutex<Option<HashMap<PathBuf, ImageProgress>>> = Mutex::new(None);

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ImageProgress {
    pub active: bool,
    pub phase: String,
    pub step: Option<u32>,
    pub total: Option<u32>,
    pub chat_id: Option<String>,
    pub source: String,
    /// Which image of a request is being made, starting at 1.
    pub image_index: u32,
    pub image_count: u32,
}

fn update_progress(home: &Path, update: impl FnOnce(&mut ImageProgress)) {
    let mut progress = PROGRESS.lock().unwrap();
    if let Some(current) = progress.as_mut().and_then(|map| map.get_mut(home)) {
        update(current);
    }
}

fn current_home() -> Option<PathBuf> {
    DEPTHS.with(|depths| depths.borrow().last().cloned())
}

pub fn progress(paths: &AppPaths) -> ImageProgress {
    PROGRESS
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|map| map.get(&paths.home))
        .cloned()
        .unwrap_or_default()
}

pub fn set_source(paths: &AppPaths, source: &str, chat_id: Option<&str>) {
    update_progress(&paths.home, |progress| {
        progress.source = source.into();
        progress.chat_id = chat_id.map(str::to_string);
    });
}

pub fn in_session(paths: &AppPaths) -> bool {
    DEPTHS.with(|depths| depths.borrow().contains(&paths.home))
}

pub fn set_waiting(paths: &AppPaths, reason: Option<&str>) {
    update_progress(&paths.home, |progress| {
        progress.phase = reason.unwrap_or("preparing").into();
        progress.step = None;
        progress.total = None;
    });
}

pub fn set_count(paths: &AppPaths, index: u32, count: u32) {
    update_progress(&paths.home, |progress| {
        if index > 1 && progress.image_index != index {
            progress.phase = "preparing".into();
            progress.step = None;
            progress.total = None;
        }
        progress.image_index = index;
        progress.image_count = count;
    });
}

pub fn set_progress(paths: &AppPaths, phase: &str, step: Option<u32>, total: Option<u32>) {
    update_progress(&paths.home, |progress| {
        progress.phase = phase.into();
        progress.step = step;
        progress.total = total;
    });
}

pub fn started() {
    if let Some(home) = current_home() {
        update_progress(&home, |progress| {
            progress.phase = "generating".into();
            progress.step = None;
            progress.total = None;
        });
    }
}

/// Reads sampling progress. Loading model weights also prints progress bars, in bytes per second.
fn sampling_step(line: &str) -> Option<(u32, u32)> {
    let (_, rest) = line.rsplit_once('|')?;
    let (counts, rate) = rest.split_once(" - ")?;
    let rate = rate.replace("\x1b[K", "");
    let rate = rate.trim();
    let rate_value = rate
        .strip_suffix("it/s")
        .or_else(|| rate.strip_suffix("s/it"))?;
    if rate_value.trim().parse::<f64>().is_err() {
        return None;
    }
    let (step, total) = counts.trim().split_once('/')?;
    let step: u32 = step.trim().parse().ok()?;
    let total: u32 = total.trim().parse().ok()?;
    (total > 0 && step <= total).then_some((step, total))
}

fn record_line(home: &Path, line: &str) {
    if let Some((step, total)) = sampling_step(line) {
        update_progress(home, |progress| {
            progress.phase = "generating".into();
            progress.step = Some(step);
            progress.total = Some(total);
        });
    } else if line.contains("sample completed in ") {
        update_progress(home, |progress| {
            progress.phase = "generating".into();
            progress.step = None;
            progress.total = None;
        });
    }
}

thread_local! {
    static DEPTHS: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

pub fn stop_path(paths: &AppPaths) -> PathBuf {
    paths.home.join("image.stop")
}

pub struct ImageSession {
    paths: AppPaths,
}

impl ImageSession {
    pub fn begin(paths: &AppPaths) -> Result<Self> {
        let mut active = ACTIVE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let homes = active.get_or_insert_with(HashMap::new);
        let nested = DEPTHS.with(|depths| depths.borrow().contains(&paths.home));
        if !nested {
            if homes.contains_key(&paths.home) {
                return Err(Error::msg(
                    "another image is already being generated. Wait for it or stop it first.",
                ));
            }
            clear_stop(&stop_path(paths))?;
            request_stop(&paths.home.join("image.active"))?;
            PROGRESS
                .lock()
                .unwrap()
                .get_or_insert_with(HashMap::new)
                .insert(
                    paths.home.clone(),
                    ImageProgress {
                        active: true,
                        phase: "preparing".into(),
                        ..ImageProgress::default()
                    },
                );
        }
        *homes.entry(paths.home.clone()).or_insert(0) += 1;
        DEPTHS.with(|depths| depths.borrow_mut().push(paths.home.clone()));
        Ok(Self {
            paths: paths.clone(),
        })
    }
}

impl Drop for ImageSession {
    fn drop(&mut self) {
        let mut active = ACTIVE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        DEPTHS.with(|depths| {
            let mut depths = depths.borrow_mut();
            if let Some(index) = depths.iter().rposition(|home| home == &self.paths.home) {
                depths.remove(index);
            }
        });
        if let Some(homes) = active.as_mut() {
            if let Some(count) = homes.get_mut(&self.paths.home) {
                *count -= 1;
                if *count == 0 {
                    homes.remove(&self.paths.home);
                    if let Some(progress) = PROGRESS.lock().unwrap().as_mut() {
                        progress.remove(&self.paths.home);
                    }
                    let _ = clear_stop(&stop_path(&self.paths));
                    let _ = clear_stop(&self.paths.home.join("image.active"));
                }
            }
        }
    }
}

pub fn active(paths: &AppPaths) -> bool {
    let active = ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    active
        .as_ref()
        .is_some_and(|homes| homes.contains_key(&paths.home))
}

pub fn stop(paths: &AppPaths) -> Result<()> {
    let active = ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if active
        .as_ref()
        .is_some_and(|homes| homes.contains_key(&paths.home))
        || paths.home.join("image.active").exists()
    {
        request_stop(&stop_path(paths))?;
    }
    Ok(())
}

pub fn check_stopped(paths: &AppPaths) -> Result<()> {
    if stop_path(paths).exists() {
        Err(Error::msg(IMAGE_STOPPED))
    } else {
        Ok(())
    }
}

fn read_pipe<R: Read + Send + 'static>(mut pipe: R) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    let home = current_home();
    std::thread::spawn(move || {
        let mut data = Vec::new();
        let mut line = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            match pipe.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => {
                    data.extend_from_slice(&buffer[..count]);
                    if let Some(home) = &home {
                        for &byte in &buffer[..count] {
                            if byte == b'\r' || byte == b'\n' {
                                record_line(home, &String::from_utf8_lossy(&line));
                                line.clear();
                            } else if line.len() < 16384 {
                                line.push(byte);
                                // The runner starts each progress update with a carriage return
                                // and ends it by clearing the rest of the line.
                                if byte == b'K' && line.ends_with(b"\x1b[K") {
                                    record_line(home, &String::from_utf8_lossy(&line));
                                    line.clear();
                                }
                            }
                        }
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        if let Some(home) = &home {
            if !line.is_empty() {
                record_line(home, &String::from_utf8_lossy(&line));
            }
        }
        let _ = tx.send(data);
    });
    rx
}

pub fn run(
    program: &str,
    args: &[String],
    cwd: Option<&Path>,
    cancel: &dyn CancelCheck,
    timeout: Duration,
    env: &[(String, String)],
) -> Result<ProcessOutput> {
    if cancel.cancelled() {
        return Err(Error::msg(IMAGE_STOPPED));
    }
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }
    for (key, value) in env {
        cmd.env(key, value);
    }
    let mut child = cmd.spawn()?;
    crate::owned::remember(child.id());
    crate::scheduler::attach_process(child.id());
    let stdout = read_pipe(child.stdout.take().expect("piped stdout"));
    let stderr = read_pipe(child.stderr.take().expect("piped stderr"));
    let started = Instant::now();
    let mut interrupted = None;
    let status = loop {
        if cancel.cancelled() {
            interrupted = Some(IMAGE_STOPPED.to_string());
        } else if started.elapsed() >= timeout {
            interrupted = Some(format!(
                "image generation timed out after {} seconds. Try a smaller image or fewer steps.",
                timeout.as_secs().max(1)
            ));
        }
        if interrupted.is_some() {
            crate::owned::stop_child(&mut child);
            break child.wait();
        }
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(err) => {
                crate::owned::stop_child(&mut child);
                let _ = child.wait();
                break Err(err);
            }
        }
    };
    crate::owned::forget(child.id());
    let stdout = stdout
        .recv_timeout(Duration::from_secs(1))
        .unwrap_or_default();
    let stderr = stderr
        .recv_timeout(Duration::from_secs(1))
        .unwrap_or_default();
    let stdout = String::from_utf8_lossy(&stdout).into_owned();
    let mut stderr = String::from_utf8_lossy(&stderr).into_owned();
    if let Some(message) = interrupted {
        return Err(Error::msg(message));
    }
    let status = status?;
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            stderr.push_str(&format!(
                "\n[E] the image process was terminated unexpectedly (signal {signal})"
            ));
        }
    }
    Ok(ProcessOutput {
        status: status.code().unwrap_or(1),
        stdout,
        stderr,
    })
}

pub fn short_error(status: i32, stderr: &str, stdout: &str) -> String {
    let lines: Vec<&str> = stderr
        .split(['\n', '\r'])
        .chain(stdout.split(['\n', '\r']))
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let lower: Vec<String> = lines.iter().map(|line| line.to_lowercase()).collect();
    if lower.iter().any(|line| {
        line.contains("out of memory")
            || line.contains("failed to allocate")
            || line.contains("cannot allocate")
            || line.contains("insufficient memory")
    }) {
        return "local image generation failed: not enough memory. Close other applications or choose a smaller image.".into();
    }
    let explicit = lines.iter().find(|line| {
        let lower = line.to_lowercase();
        line.contains("[E]")
            || lower.starts_with("error")
            || lower.contains("error:")
            || lower.contains("terminated unexpectedly")
    });
    let fallback = || {
        lines.iter().rev().find(|line| {
            let lower = line.to_lowercase();
            (lower.contains("failed") || lower.contains("cannot ") || lower.contains("missing"))
                && !lower.contains("ggml_metal")
        })
    };
    let single = || {
        (lines.len() == 1
            && lines[0].chars().count() <= 180
            && !lines[0].to_lowercase().contains("ggml_metal"))
        .then(|| &lines[0])
    };
    match explicit.or_else(fallback).or_else(single) {
        Some(line) => {
            let mut text = line.replace("[E]", "").trim().to_string();
            if let Some((before, _)) = text.split_once(" --- ") {
                text = before.trim().to_string();
            }
            if text.chars().count() > 180 {
                text = text.chars().take(177).collect::<String>() + "...";
            }
            format!("local image generation failed: {text}")
        }
        None => format!(
            "local image generation failed: the image process exited unexpectedly (code {status}). Try again."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runners::{NeverCancel, PathCancel};

    #[test]
    fn next_image_starts_fresh_progress() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let _session = ImageSession::begin(&paths).unwrap();
        set_count(&paths, 1, 3);
        set_progress(&paths, "generating", Some(2), Some(4));
        set_count(&paths, 1, 3);
        assert_eq!(progress(&paths).step, Some(2));
        set_count(&paths, 2, 3);
        let now = progress(&paths);
        assert_eq!((now.image_index, now.image_count, now.step), (2, 3, None));
        assert_eq!(now.phase, "preparing");
    }

    #[test]
    fn sessions_keep_stop_requests_and_prevent_parallel_images() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        stop(&paths).unwrap();
        assert!(check_stopped(&paths).is_ok());
        {
            let _outer = ImageSession::begin(&paths).unwrap();
            let other = paths.clone();
            assert!(
                std::thread::spawn(move || ImageSession::begin(&other).is_err())
                    .join()
                    .unwrap()
            );
            {
                let _inner = ImageSession::begin(&paths).unwrap();
                stop(&paths).unwrap();
            }
            assert!(check_stopped(&paths).is_err());
        }
        assert!(check_stopped(&paths).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn image_process_stops_times_out_and_reports_signals() {
        let _guard = crate::owned::TEST_PROCESS_LOCK
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let flag = dir.path().join("stop");
        let ok = run(
            "/bin/sh",
            &["-c".into(), "echo hello; echo there >&2".into()],
            Some(dir.path()),
            &NeverCancel,
            Duration::from_secs(5),
            &[],
        )
        .unwrap();
        assert_eq!(ok.status, 0);
        assert_eq!(ok.stdout.trim(), "hello");
        assert_eq!(ok.stderr.trim(), "there");

        let sleep = vec!["-c".to_string(), "exec sleep 30".to_string()];
        let timeout = run(
            "/bin/sh",
            &sleep,
            None,
            &NeverCancel,
            Duration::from_millis(100),
            &[],
        )
        .unwrap_err();
        assert!(timeout.to_string().contains("timed out"));

        let writer = flag.clone();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            std::fs::write(writer, b"stop").unwrap();
        });
        let cancel = PathCancel { path: flag.clone() };
        let stopped = run(
            "/bin/sh",
            &sleep,
            None,
            &cancel,
            Duration::from_secs(5),
            &[],
        )
        .unwrap_err();
        handle.join().unwrap();
        assert_eq!(stopped.to_string(), IMAGE_STOPPED);
        assert_eq!(
            run(
                "/bin/sh",
                &sleep,
                None,
                &cancel,
                Duration::from_secs(5),
                &[]
            )
            .unwrap_err()
            .to_string(),
            IMAGE_STOPPED
        );

        let killed = run(
            "/bin/sh",
            &["-c".into(), "kill -9 $$".into()],
            None,
            &NeverCancel,
            Duration::from_secs(5),
            &[],
        )
        .unwrap();
        assert!(short_error(killed.status, &killed.stderr, &killed.stdout).contains("signal 9"));
    }

    #[test]
    fn image_errors_are_short_and_specific() {
        assert_eq!(
            short_error(1, "startup\n[E] cannot load model --- main.cpp:1\n", ""),
            "local image generation failed: cannot load model"
        );
        assert!(short_error(1, "failed to allocate buffer", "").contains("not enough memory"));
        assert_eq!(
            short_error(1, "", "loading failed"),
            "local image generation failed: loading failed"
        );
        assert!(short_error(1, "ggml_metal_device_init: testing", "").contains("code 1"));
        let long = format!("error: {}", "x".repeat(300));
        assert!(short_error(1, &long, "").len() < 220);
    }

    #[test]
    fn reports_sampling_progress_without_counting_model_loading() {
        assert_eq!(
            sampling_step("  |====>     |  3/35 -   5.12s/it\x1b[K"),
            Some((3, 35))
        );
        assert_eq!(sampling_step("|====| 2/2 - 16.68it/s"), Some((2, 2)));
        for line in [
            "|####| 280/280 -   1.67GB/s",
            "loading 280/1229 tensors",
            "|####| 36/35 - 1.0s/it",
            "|####| 0/0 - 1.0s/it",
            "|####| bad - 1.0s/it",
            "|####| x/2 - 1.0s/it",
            "|####| 1/x - 1.0s/it",
            "|####| 1/2",
            "|####| 1/2 - ?s/it",
        ] {
            assert_eq!(sampling_step(line), None, "{line}");
        }

        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        assert!(!progress(&paths).active);
        started();
        {
            let _session = ImageSession::begin(&paths).unwrap();
            set_source(&paths, "chat", Some("chat-1"));
            assert_eq!(progress(&paths).phase, "preparing");
            started();
            assert_eq!(progress(&paths).phase, "generating");

            let output = b"|##| 10/10 - 2.0GB/s\r|=> | 1/4 - 2.0s/it\x1b[K";
            let received = read_pipe(std::io::Cursor::new(output.to_vec()))
                .recv()
                .unwrap();
            assert_eq!(received, output);
            let current = progress(&paths);
            assert_eq!((current.step, current.total), (Some(1), Some(4)));
            assert_eq!(current.chat_id.as_deref(), Some("chat-1"));
            assert_eq!(current.source, "chat");

            read_pipe(std::io::Cursor::new(
                b"[I] sample completed in 2 ms".to_vec(),
            ))
            .recv()
            .unwrap();
            assert_eq!(progress(&paths).step, None);
            read_pipe(std::io::Cursor::new(b"|==| 3/4 - 1.0s/it\n".to_vec()))
                .recv()
                .unwrap();
            assert_eq!(progress(&paths).step, Some(3));
        }
        assert_eq!(progress(&paths), ImageProgress::default());
    }
}

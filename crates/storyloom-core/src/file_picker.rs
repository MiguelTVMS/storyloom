use std::path::{Path, PathBuf};
#[cfg(not(windows))]
use std::process::{Command, Output};

use serde::Serialize;

use crate::error::{Error, Result};

const MAX_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickedFile {
    pub name: String,
    pub mime: String,
    pub data: String,
}

const TYPES: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("bmp", "image/bmp"),
    ("webp", "image/webp"),
    ("wav", "audio/wav"),
    ("mp3", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("ogg", "audio/ogg"),
    ("flac", "audio/flac"),
    ("mp4", "video/mp4"),
    ("webm", "video/webm"),
];

pub fn extensions(accept: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for item in accept
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
    {
        let item = item.to_ascii_lowercase();
        let mut push = |ext: &str| {
            if !found.iter().any(|known| known == ext) {
                found.push(ext.to_string());
            }
        };
        if let Some(ext) = item.strip_prefix('.') {
            if !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
                push(ext);
            }
            continue;
        }
        for (ext, mime) in TYPES {
            let group = item.strip_suffix('*');
            if *mime == item || group.is_some_and(|group| mime.starts_with(group)) {
                push(ext);
            }
        }
    }
    found
}

fn mime_for(path: &Path) -> String {
    let ext = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    TYPES
        .iter()
        .find(|(known, _)| *known == ext)
        .map(|(_, mime)| (*mime).to_string())
        .unwrap_or_else(|| "application/octet-stream".into())
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

pub fn read_picked(paths: &[PathBuf]) -> Result<Vec<PickedFile>> {
    let mut files = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if std::fs::metadata(path)?.len() > MAX_BYTES {
            return Err(Error::msg(format!("{name} is too large")));
        }
        files.push(PickedFile {
            name,
            mime: mime_for(path),
            data: base64(&std::fs::read(path)?),
        });
    }
    Ok(files)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn filter_text(accept: &str) -> String {
    let exts = extensions(accept);
    let mut text = String::new();
    if !exts.is_empty() {
        let pattern = exts
            .iter()
            .map(|ext| format!("*.{ext}"))
            .collect::<Vec<_>>()
            .join(";");
        text.push_str(&format!("{pattern}\0{pattern}\0"));
    }
    text.push_str("*.*\0*.*\0\0");
    text
}

#[cfg_attr(not(windows), allow(dead_code))]
fn parse_selection(buffer: &[u16]) -> Vec<PathBuf> {
    let parts: Vec<String> = buffer
        .split(|unit| *unit == 0)
        .take_while(|part| !part.is_empty())
        .map(String::from_utf16_lossy)
        .collect();
    match parts.as_slice() {
        [] => Vec::new(),
        [one] => vec![PathBuf::from(one)],
        [dir, names @ ..] => names.iter().map(|name| Path::new(dir).join(name)).collect(),
    }
}

/// Opens the operating system's file dialog. WebView2 can fail to open its own.
pub fn pick_files(owner: isize, accept: &str, multiple: bool) -> Result<Vec<PickedFile>> {
    #[cfg(windows)]
    {
        read_picked(&windows_dialog(owner, accept, multiple)?)
    }
    #[cfg(not(windows))]
    {
        let _ = (owner, accept, multiple);
        Err(Error::Unsupported(
            "the native file picker is only used on Windows".into(),
        ))
    }
}

/// Opens a file dialog and returns only the chosen path, so large model files are not read.
pub fn pick_path(owner: isize, accept: &str) -> Result<Option<PathBuf>> {
    #[cfg(windows)]
    {
        Ok(windows_dialog(owner, accept, false)?.into_iter().next())
    }
    #[cfg(not(windows))]
    {
        let _ = owner;
        pick_with(
            &path_dialogs(std::env::consts::OS, accept),
            |program, args| Command::new(program).args(args).output(),
        )
    }
}

#[cfg(not(windows))]
fn path_dialogs(os: &str, accept: &str) -> Vec<(&'static str, Vec<String>)> {
    if os == "macos" {
        return vec![(
            "osascript",
            ["-e", "activate", "-e", "POSIX path of (choose file)"]
                .map(String::from)
                .to_vec(),
        )];
    }
    let exts = extensions(accept);
    let pattern = if exts.is_empty() {
        "*".to_string()
    } else {
        exts.iter()
            .map(|ext| format!("*.{ext}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    vec![
        (
            "zenity",
            vec![
                "--file-selection".into(),
                format!("--file-filter={pattern}"),
            ],
        ),
        (
            "kdialog",
            vec!["--getopenfilename".into(), ".".into(), pattern],
        ),
    ]
}

#[cfg(not(windows))]
fn pick_with(
    dialogs: &[(&str, Vec<String>)],
    run: impl Fn(&str, &[String]) -> std::io::Result<Output>,
) -> Result<Option<PathBuf>> {
    for (program, args) in dialogs {
        let Ok(output) = run(program, args) else {
            continue;
        };
        let chosen = String::from_utf8_lossy(&output.stdout);
        let chosen = chosen.trim_end_matches(['\r', '\n']);
        return Ok((output.status.success() && !chosen.is_empty()).then(|| PathBuf::from(chosen)));
    }
    Err(Error::Unsupported(
        "no file picker is available on this computer".into(),
    ))
}

#[cfg(windows)]
fn windows_dialog(owner: isize, accept: &str, multiple: bool) -> Result<Vec<PathBuf>> {
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, OFN_ALLOWMULTISELECT, OFN_EXPLORER,
        OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let filter: Vec<u16> = filter_text(accept).encode_utf16().collect();
    let mut buffer = vec![0u16; 32 * 1024];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        Flags: OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | if multiple { OFN_ALLOWMULTISELECT } else { 0 },
        ..OPENFILENAMEW::default()
    };
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        let code = unsafe { CommDlgExtendedError() };
        if code != 0 {
            return Err(Error::msg(format!("the file picker failed ({code})")));
        }
        return Ok(Vec::new());
    }
    Ok(parse_selection(&buffer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn picks_a_model_path() {
        assert_eq!(path_dialogs("macos", ".gguf")[0].0, "osascript");
        assert_eq!(
            path_dialogs("linux", ".gguf,.sft")[0].1[1],
            "--file-filter=*.gguf *.sft"
        );
        assert_eq!(path_dialogs("linux", "")[1].1[2], "*");
        let dialogs = path_dialogs("linux", ".gguf");
        let shell = |script: &'static str| {
            move |program: &str, _: &[String]| -> std::io::Result<Output> {
                if program == "zenity" {
                    return Err(std::io::ErrorKind::NotFound.into());
                }
                Command::new("sh").args(["-c", script]).output()
            }
        };
        assert_eq!(
            pick_with(&dialogs, shell("echo /models/a.gguf")).unwrap(),
            Some(PathBuf::from("/models/a.gguf"))
        );
        assert_eq!(pick_with(&dialogs, shell("exit 1")).unwrap(), None);
        let none = [("storyloom-no-such-picker", Vec::new())];
        assert!(pick_with(&none, |program, args| Command::new(program)
            .args(args)
            .output())
        .is_err());
    }

    #[test]
    fn maps_accept_lists_and_reads_files() {
        assert_eq!(extensions("image/png, image/jpeg"), ["png", "jpg", "jpeg"]);
        assert!(extensions("image/*").contains(&"webp".to_string()));
        assert!(extensions("audio/*").contains(&"wav".to_string()));
        assert_eq!(extensions(".txt,.txt,.;x,."), ["txt"]);
        assert!(filter_text("image/png").starts_with("*.png\0*.png\0"));
        assert_eq!(filter_text(""), "*.*\0*.*\0\0");
        let wide = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        assert!(parse_selection(&wide("\0\0")).is_empty());
        assert_eq!(
            parse_selection(&wide("a.png\0\0")),
            [PathBuf::from("a.png")]
        );
        assert_eq!(
            parse_selection(&wide("dir\0a.png\0b.png\0\0")),
            [
                Path::new("dir").join("a.png"),
                Path::new("dir").join("b.png")
            ]
        );
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("a.PNG");
        let other = dir.path().join("b");
        std::fs::write(&image, b"foo").unwrap();
        std::fs::write(&other, b"f").unwrap();
        let files = read_picked(&[image, other]).unwrap();
        assert_eq!(files[0].name, "a.PNG");
        assert_eq!(files[0].mime, "image/png");
        assert_eq!(files[0].data, "Zm9v");
        assert_eq!(files[1].mime, "application/octet-stream");
        assert!(read_picked(&[dir.path().join("missing")]).is_err());
    }
}

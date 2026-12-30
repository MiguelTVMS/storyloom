use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::error::{Error, Result};
use crate::fetch::{clear_macos_quarantine, extract_archive, find_file, Downloader};
use crate::paths::AppPaths;
use crate::runners::ProcessRunner;

pub const UV_VERSION: &str = "0.14.0";
pub const PYTHON_VERSION: &str = "3.12";

static DESKTOP: AtomicBool = AtomicBool::new(false);

/// Lets the desktop app set up the runtimes it needs without developer tools.
pub fn enable_desktop() {
    DESKTOP.store(true, Ordering::SeqCst);
}

pub fn desktop() -> bool {
    DESKTOP.load(Ordering::SeqCst)
}

static INSTALLING: Mutex<()> = Mutex::new(());

pub fn installing() -> std::sync::MutexGuard<'static, ()> {
    INSTALLING.lock().unwrap_or_else(|err| err.into_inner())
}

pub fn uv_url(os: &str, arch: &str) -> Result<String> {
    let asset = match (os, arch) {
        ("macos", "aarch64" | "x86_64") => format!("uv-{arch}-apple-darwin.tar.gz"),
        ("linux", "aarch64" | "x86_64") => format!("uv-{arch}-unknown-linux-gnu.tar.gz"),
        ("windows", "aarch64" | "x86_64") => format!("uv-{arch}-pc-windows-msvc.zip"),
        _ => {
            return Err(Error::Unsupported(format!(
                "no managed Python for {os}/{arch}"
            )))
        }
    };
    Ok(format!(
        "https://github.com/astral-sh/uv/releases/download/{UV_VERSION}/{asset}"
    ))
}

fn root(paths: &AppPaths) -> PathBuf {
    paths.runners_dir().join("python")
}

fn uv_binary(paths: &AppPaths, downloader: &dyn Downloader) -> Result<PathBuf> {
    let os = std::env::consts::OS;
    uv_binary_for(paths, downloader, &uv_url(os, std::env::consts::ARCH)?)
}

fn uv_binary_for(paths: &AppPaths, downloader: &dyn Downloader, url: &str) -> Result<PathBuf> {
    let dest = root(paths).join(format!("uv-{UV_VERSION}"));
    if let Ok(binary) = find_file(&dest, &["uv"]) {
        return Ok(binary);
    }
    let name = url.rsplit('/').next().unwrap_or("uv.tar.gz");
    let archive = paths.downloads_dir().join(name);
    downloader.download(url, &archive)?;
    if dest.exists() {
        std::fs::remove_dir_all(&dest)?;
    }
    let extracted = extract_archive(&archive, &dest);
    let _ = std::fs::remove_file(&archive);
    extracted?;
    clear_macos_quarantine(&dest)?;
    let binary = find_file(&dest, &["uv"])?;
    crate::runners::make_executable(&binary)?;
    Ok(binary)
}

/// Creates a Python environment with a private Python, so a release build needs no developer tools.
pub fn create_managed(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    processes: &dyn ProcessRunner,
    venv: &Path,
) -> Result<()> {
    let uv = uv_binary(paths, downloader)?;
    let home = root(paths);
    let env = [
        ("UV_PYTHON_INSTALL_DIR", home.join("interpreters")),
        ("UV_CACHE_DIR", home.join("cache")),
        ("UV_PYTHON_BIN_DIR", home.join("bin")),
        ("UV_TOOL_DIR", home.join("tools")),
        ("UV_TOOL_BIN_DIR", home.join("bin")),
    ]
    .map(|(key, value)| (key.to_string(), value.to_string_lossy().into_owned()));
    let ran = processes.run_env(
        &uv.to_string_lossy(),
        &[
            "venv".into(),
            "--no-config".into(),
            "--managed-python".into(),
            "--seed".into(),
            "--python".into(),
            PYTHON_VERSION.into(),
            "--clear".into(),
            venv.to_string_lossy().into(),
        ],
        None,
        &env,
    )?;
    if ran.status != 0 {
        return Err(Error::msg(format!(
            "managed Python could not start: {}",
            ran.stderr.trim()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runners::ProcessOutput;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    struct One(Vec<u8>);
    impl Downloader for One {
        fn download(&self, _url: &str, dest: &Path) -> Result<u64> {
            std::fs::write(dest, &self.0)?;
            Ok(self.0.len() as u64)
        }
    }

    struct Uv(i32);
    impl ProcessRunner for Uv {
        fn run_env(
            &self,
            program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            assert!(program.contains("uv"));
            assert_eq!(args[0], "venv");
            assert!(args.contains(&PYTHON_VERSION.to_string()));
            assert!(env.iter().any(|(key, _)| key == "UV_PYTHON_INSTALL_DIR"));
            Ok(ProcessOutput {
                status: self.0,
                stdout: String::new(),
                stderr: "broken".into(),
            })
        }
    }

    fn archive() -> Vec<u8> {
        let mut encoded = Vec::new();
        if cfg!(windows) {
            use std::io::Write;
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut encoded));
            zip.start_file("uv.exe", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"uv").unwrap();
            zip.finish().unwrap();
            return encoded;
        }
        let encoder = GzEncoder::new(&mut encoded, Compression::default());
        let mut builder = tar::Builder::new(encoder);
        let mut header = tar::Header::new_gnu();
        header.set_size(2);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "uv-dist/uv", &b"uv"[..])
            .unwrap();
        builder.into_inner().unwrap().finish().unwrap();
        encoded
    }

    #[test]
    fn creates_a_managed_environment() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        std::fs::create_dir_all(root(&paths).join(format!("uv-{UV_VERSION}"))).unwrap();
        let downloader = One(archive());
        let venv = dir.path().join("venv");
        create_managed(&paths, &downloader, &Uv(0), &venv).unwrap();
        let err = create_managed(&paths, &One(Vec::new()), &Uv(1), &venv).unwrap_err();
        assert!(err.to_string().contains("broken"));
        assert!(uv_url("windows", "x86_64").unwrap().ends_with(".zip"));
        assert!(uv_url("linux", "aarch64").unwrap().contains("linux-gnu"));
        assert!(uv_url("macos", "aarch64").unwrap().contains("apple-darwin"));
        assert!(uv_url("test", "aarch64").is_err());
        let _held = installing();
    }
}

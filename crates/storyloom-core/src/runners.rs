use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::catalog::{
    ensure_runner_supported, llama_cpp_cudart_url, llama_cpp_url_for, runner_backend, runner_by_id,
    runner_catalog, runner_supported, sd_cpp_cudart_url, sd_cpp_url_for, ModelFormat,
    RunnerBackend, RunnerSpec,
};
use crate::error::{Error, Result};
use crate::fetch::{clear_macos_quarantine, extract_archive, find_file, Downloader};
use crate::hardware::HardwareInfo;
use crate::paths::AppPaths;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledRunner {
    pub id: String,
    pub name: String,
    pub version: String,
    pub formats: Vec<ModelFormat>,
    pub install_dir: PathBuf,
    pub binary: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunnerStatus {
    pub spec: RunnerSpec,
    pub installed: bool,
    pub recommended: bool,
    pub binary: Option<PathBuf>,
    pub backend: RunnerBackend,
    pub supported: bool,
    /// The version on this computer, when the runner is installed.
    #[serde(default)]
    pub installed_version: Option<String>,
    /// Whether this app ships a newer version than the installed one.
    #[serde(default)]
    pub update_available: bool,
}

pub trait CancelCheck: Send + Sync {
    fn cancelled(&self) -> bool;
}

pub struct NeverCancel;

impl CancelCheck for NeverCancel {
    fn cancelled(&self) -> bool {
        false
    }
}

pub struct PathCancel {
    pub path: PathBuf,
}

impl CancelCheck for PathCancel {
    fn cancelled(&self) -> bool {
        self.path.exists()
    }
}

pub trait ProcessRunner: Send + Sync {
    /// Calls one tool on an MCP server that talks over stdio and returns its text.
    fn call_mcp_tool(&self, call: &crate::web_search::McpCall) -> Result<String> {
        let _ = call;
        Err(Error::msg("this process runner cannot call MCP servers"))
    }

    fn run(&self, program: &str, args: &[String], cwd: Option<&PathBuf>) -> Result<ProcessOutput> {
        self.run_env(program, args, cwd, &[])
    }

    fn run_env(
        &self,
        program: &str,
        args: &[String],
        cwd: Option<&PathBuf>,
        env: &[(String, String)],
    ) -> Result<ProcessOutput>;

    fn run_image(
        &self,
        program: &str,
        args: &[String],
        cwd: Option<&PathBuf>,
        cancel: &dyn CancelCheck,
        _timeout: Duration,
        env: &[(String, String)],
    ) -> Result<ProcessOutput> {
        if cancel.cancelled() {
            return Err(Error::msg(crate::image_job::IMAGE_STOPPED));
        }
        let output = self.run_env(program, args, cwd, env)?;
        if cancel.cancelled() {
            return Err(Error::msg(crate::image_job::IMAGE_STOPPED));
        }
        Ok(output)
    }

    fn run_stream_env(
        &self,
        program: &str,
        args: &[String],
        cwd: Option<&PathBuf>,
        env: &[(String, String)],
        cancel: &dyn CancelCheck,
        on_chunk: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<StreamOutput> {
        if cancel.cancelled() {
            return Ok(StreamOutput {
                output: ProcessOutput {
                    status: 0,
                    stdout: String::new(),
                    stderr: String::new(),
                },
                stopped: true,
            });
        }
        let output = self.run_env(program, args, cwd, env)?;
        if !output.stdout.is_empty() {
            on_chunk(&output.stdout)?;
        }
        Ok(StreamOutput {
            stopped: cancel.cancelled(),
            output,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ProcessOutput {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone)]
pub struct StreamOutput {
    pub output: ProcessOutput,
    pub stopped: bool,
}

pub struct StdProcessRunner;

impl ProcessRunner for StdProcessRunner {
    fn call_mcp_tool(&self, call: &crate::web_search::McpCall) -> Result<String> {
        let mut command = Command::new(&call.program);
        command.args(&call.args).envs(call.env.iter().copied());
        hide_windows_console(&mut command);
        crate::web_search::call_over_stdio(command, call)
    }

    fn run_image(
        &self,
        program: &str,
        args: &[String],
        cwd: Option<&PathBuf>,
        cancel: &dyn CancelCheck,
        timeout: Duration,
        env: &[(String, String)],
    ) -> Result<ProcessOutput> {
        crate::image_job::run(
            program,
            args,
            cwd.map(|path| path.as_path()),
            cancel,
            timeout,
            env,
        )
    }

    fn run_env(
        &self,
        program: &str,
        args: &[String],
        cwd: Option<&PathBuf>,
        env: &[(String, String)],
    ) -> Result<ProcessOutput> {
        let mut cmd = Command::new(program);
        cmd.args(args);
        if let Some(cwd) = cwd {
            cmd.current_dir(cwd);
        }
        for (key, value) in env {
            cmd.env(key, value);
        }
        hide_windows_console(&mut cmd);
        let output = cmd.output()?;
        Ok(ProcessOutput {
            status: output.status.code().unwrap_or(1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }

    fn run_stream_env(
        &self,
        program: &str,
        args: &[String],
        cwd: Option<&PathBuf>,
        env: &[(String, String)],
        cancel: &dyn CancelCheck,
        on_chunk: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<StreamOutput> {
        stream_command(program, args, cwd, env, cancel, on_chunk)
    }
}

enum StreamMsg {
    Chunk(Vec<u8>),
    Eof,
}

fn stream_command(
    program: &str,
    args: &[String],
    cwd: Option<&PathBuf>,
    env: &[(String, String)],
    cancel: &dyn CancelCheck,
    on_chunk: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<StreamOutput> {
    if cancel.cancelled() {
        return Ok(StreamOutput {
            output: ProcessOutput {
                status: 0,
                stdout: String::new(),
                stderr: String::new(),
            },
            stopped: true,
        });
    }
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_windows_console(&mut cmd);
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
    crate::scheduler::start_pacing();
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| Error::msg("local generation stdout is missing"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| Error::msg("local generation stderr is missing"))?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut stdout = stdout;
        let mut buf = [0_u8; 256];
        loop {
            match stdout.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if tx.send(StreamMsg::Chunk(buf[..n].to_vec())).is_err() {
                        return;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = tx.send(StreamMsg::Eof);
    });
    let stderr_thread = std::thread::spawn(move || {
        let mut stderr = stderr;
        let mut collected = Vec::new();
        let _ = stderr.read_to_end(&mut collected);
        collected
    });

    let mut stdout_bytes = Vec::new();
    let mut pending = Vec::new();
    let mut stopped = false;
    let mut callback_error = None;
    loop {
        if cancel.cancelled() {
            stopped = true;
            kill_child(&mut child);
            break;
        }
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(StreamMsg::Chunk(bytes)) => {
                stdout_bytes.extend_from_slice(&bytes);
                pending.extend_from_slice(&bytes);
                if let Err(err) = emit_utf8(&mut pending, on_chunk) {
                    callback_error = Some(err);
                    kill_child(&mut child);
                    break;
                }
            }
            Ok(StreamMsg::Eof) => break,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    if stopped || callback_error.is_some() {
        while let Ok(msg) = rx.try_recv() {
            if let StreamMsg::Chunk(bytes) = msg {
                stdout_bytes.extend_from_slice(&bytes);
                pending.extend_from_slice(&bytes);
            }
        }
    } else {
        loop {
            match rx.recv_timeout(Duration::from_millis(40)) {
                Ok(StreamMsg::Chunk(bytes)) => {
                    stdout_bytes.extend_from_slice(&bytes);
                    pending.extend_from_slice(&bytes);
                    if let Err(err) = emit_utf8(&mut pending, on_chunk) {
                        callback_error = Some(err);
                        kill_child(&mut child);
                        break;
                    }
                }
                Ok(StreamMsg::Eof) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    if cancel.cancelled() {
                        stopped = true;
                        kill_child(&mut child);
                        break;
                    }
                }
            }
        }
    }
    if !pending.is_empty() {
        let leftover = String::from_utf8_lossy(&pending).to_string();
        pending.clear();
        if callback_error.is_none() && !leftover.is_empty() {
            if let Err(err) = on_chunk(&leftover) {
                callback_error = Some(err);
            }
        }
    }
    let status = child.wait()?.code().unwrap_or(1);
    crate::owned::forget(child.id());
    let stderr_bytes = stderr_thread.join().unwrap_or_default();
    if let Some(err) = callback_error {
        return Err(err);
    }
    Ok(StreamOutput {
        output: ProcessOutput {
            status: if stopped { 0 } else { status },
            stdout: String::from_utf8_lossy(&stdout_bytes).to_string(),
            stderr: String::from_utf8_lossy(&stderr_bytes).to_string(),
        },
        stopped,
    })
}

fn kill_child(child: &mut std::process::Child) {
    crate::owned::stop_child(child);
}

fn emit_utf8(pending: &mut Vec<u8>, on_chunk: &mut dyn FnMut(&str) -> Result<()>) -> Result<()> {
    match std::str::from_utf8(pending) {
        Ok(text) => {
            if !text.is_empty() {
                on_chunk(text)?;
            }
            pending.clear();
            Ok(())
        }
        Err(err) => {
            let valid = err.valid_up_to();
            if valid > 0 {
                let text = std::str::from_utf8(&pending[..valid]).unwrap_or("");
                if !text.is_empty() {
                    on_chunk(text)?;
                }
                pending.drain(..valid);
            }
            Ok(())
        }
    }
}

pub fn request_stop(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, b"stop\n")?;
    Ok(())
}

pub fn clear_stop(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

pub fn load_installed(paths: &AppPaths) -> Result<Vec<InstalledRunner>> {
    let path = paths.installed_runners_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

pub fn save_installed(paths: &AppPaths, runners: &[InstalledRunner]) -> Result<()> {
    paths.ensure_layout()?;
    crate::paths::write_replacing(
        &paths.installed_runners_path(),
        serde_json::to_string_pretty(runners)?,
    )?;
    Ok(())
}

pub fn list_runners(
    paths: &AppPaths,
    hardware: &HardwareInfo,
    preferred_runner: &str,
) -> Result<Vec<RunnerStatus>> {
    let installed = load_installed(paths)?;
    Ok(runner_catalog()
        .into_iter()
        .map(|spec| {
            let found = installed.iter().find(|item| item.id == spec.id);
            RunnerStatus {
                recommended: spec.id == preferred_runner,
                installed: found.is_some(),
                installed_version: found.map(|item| item.version.clone()),
                update_available: found.is_some_and(|item| outdated(item, &spec)),
                binary: found.map(|item| item.binary.clone()),
                backend: runner_backend(hardware, &spec.id),
                supported: runner_supported(hardware, &spec),
                spec,
            }
        })
        .collect())
}

fn packages(id: &str) -> Vec<(&'static str, &'static str)> {
    match id {
        "mlx" => vec![
            ("mlx_lm", crate::catalog::MLX_LM_VERSION),
            ("mlx_vlm", crate::catalog::MLX_VLM_VERSION),
        ],
        "kokoro" => vec![("mlx_audio", crate::catalog::MLX_AUDIO_VERSION)],
        _ => Vec::new(),
    }
}

/// The version of a Python package in a runner's environment.
fn package_version(dir: &Path, package: &str) -> Option<String> {
    let prefix = format!("{package}-");
    std::fs::read_dir(dir.join("venv/lib"))
        .ok()?
        .flatten()
        .find_map(|python| {
            std::fs::read_dir(python.path().join("site-packages"))
                .ok()?
                .flatten()
                .find_map(|entry| {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    name.strip_prefix(&prefix)?
                        .strip_suffix(".dist-info")
                        .map(str::to_string)
                })
        })
}

fn outdated(installed: &InstalledRunner, spec: &RunnerSpec) -> bool {
    if spec.id == crate::mock::MOCK_RUNNER_ID {
        return false;
    }
    installed.version != spec.version
        || packages(&spec.id).into_iter().any(|(package, wanted)| {
            package_version(&installed.install_dir, package).is_some_and(|found| found != wanted)
        })
}

pub fn installed_runner<'a>(
    runners: &'a [InstalledRunner],
    id: &str,
) -> Result<&'a InstalledRunner> {
    runners
        .iter()
        .find(|runner| runner.id == id)
        .ok_or_else(|| Error::msg(format!("runner {id} is not installed")))
}

pub fn install_runner(
    paths: &AppPaths,
    hardware: &HardwareInfo,
    downloader: &dyn Downloader,
    processes: &dyn ProcessRunner,
    id: &str,
) -> Result<InstalledRunner> {
    let spec = runner_by_id(id)?;
    ensure_runner_supported(hardware, &spec)?;
    paths.ensure_layout()?;
    let _one = crate::python_env::installing();
    install_locked(paths, hardware, downloader, processes, &spec)
}

/// Returns the runner, installing it first when this machine can run it.
pub fn ensure_runner(
    paths: &AppPaths,
    hardware: &HardwareInfo,
    downloader: &dyn Downloader,
    processes: &dyn ProcessRunner,
    id: &str,
) -> Result<InstalledRunner> {
    let installed = load_installed(paths)?;
    if let Ok(found) = installed_runner(&installed, id) {
        if found.binary.exists() {
            return Ok(found.clone());
        }
    }
    let spec = runner_by_id(id)?;
    ensure_runner_supported(hardware, &spec)?;
    paths.ensure_layout()?;
    let _one = crate::python_env::installing();
    if let Ok(found) = installed_runner(&load_installed(paths)?, id) {
        if found.binary.exists() {
            return Ok(found.clone());
        }
    }
    install_locked(paths, hardware, downloader, processes, &spec)
}

fn install_locked(
    paths: &AppPaths,
    hardware: &HardwareInfo,
    downloader: &dyn Downloader,
    processes: &dyn ProcessRunner,
    spec: &RunnerSpec,
) -> Result<InstalledRunner> {
    let installed = match spec.id.as_str() {
        "llama.cpp" => install_llama_cpp(paths, hardware, downloader, spec)?,
        "mlx" => install_mlx(paths, downloader, processes, spec)?,
        "stable-diffusion.cpp" => install_sd_cpp(paths, hardware, downloader, spec)?,
        "kokoro" => install_kokoro(paths, downloader, processes, spec)?,
        "mflux" => install_mflux(paths, downloader, processes, spec)?,
        "mock" => crate::mock::install_runner(paths)?,
        other => return Err(Error::msg(format!("cannot install runner {other}"))),
    };
    let mut all = load_installed(paths)?;
    all.retain(|item| item.id != installed.id);
    all.push(installed.clone());
    save_installed(paths, &all)?;
    Ok(installed)
}

fn install_llama_cpp(
    paths: &AppPaths,
    hardware: &HardwareInfo,
    downloader: &dyn Downloader,
    spec: &RunnerSpec,
) -> Result<InstalledRunner> {
    let url = llama_cpp_url_for(hardware, &spec.version)?;
    let filename = url.rsplit('/').next().unwrap_or("llama.tar.gz");
    let archive = paths.downloads_dir().join(filename);
    downloader.download(&url, &archive)?;
    let dest = paths.runner_dir(&spec.id, &spec.version);
    if dest.exists() {
        std::fs::remove_dir_all(&dest)?;
    }
    extract_archive(&archive, &dest)?;
    install_cudart(
        paths,
        downloader,
        llama_cpp_cudart_url(hardware, &spec.version),
        &dest,
    )?;
    clear_macos_quarantine(&dest)?;
    let binary = find_file(&dest, &["llama-completion", "llama-cli"])?;
    make_executable(&binary)?;
    Ok(InstalledRunner {
        id: spec.id.clone(),
        name: spec.name.clone(),
        version: spec.version.clone(),
        formats: spec.formats.clone(),
        install_dir: dest,
        binary,
    })
}

fn install_sd_cpp(
    paths: &AppPaths,
    hardware: &HardwareInfo,
    downloader: &dyn Downloader,
    spec: &RunnerSpec,
) -> Result<InstalledRunner> {
    let dest = paths.runner_dir(&spec.id, &spec.version);
    if let Ok(binary) = find_file(&dest, &["sd-cli", "sd"]) {
        make_executable(&binary)?;
        return Ok(InstalledRunner {
            id: spec.id.clone(),
            name: spec.name.clone(),
            version: spec.version.clone(),
            formats: spec.formats.clone(),
            install_dir: dest,
            binary,
        });
    }
    let url = sd_cpp_url_for(hardware, &spec.version)?;
    let filename = url.rsplit('/').next().unwrap_or("sd.zip");
    let archive = paths.downloads_dir().join(filename);
    if !archive.exists() {
        downloader.download(&url, &archive)?;
    }
    if dest.exists() {
        std::fs::remove_dir_all(&dest)?;
    }
    extract_archive(&archive, &dest)?;
    install_cudart(
        paths,
        downloader,
        sd_cpp_cudart_url(hardware, &spec.version),
        &dest,
    )?;
    clear_macos_quarantine(&dest)?;
    let binary = find_file(&dest, &["sd-cli", "sd"])?;
    make_executable(&binary)?;
    Ok(InstalledRunner {
        id: spec.id.clone(),
        name: spec.name.clone(),
        version: spec.version.clone(),
        formats: spec.formats.clone(),
        install_dir: dest,
        binary,
    })
}

/// Creates a Python environment and reports whether it uses the managed Python.
fn create_venv(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    processes: &dyn ProcessRunner,
    venv: &Path,
    label: &str,
    managed: bool,
) -> Result<bool> {
    let mut reason = String::new();
    if managed {
        match crate::python_env::create_managed(paths, downloader, processes, venv) {
            Ok(()) => return Ok(true),
            Err(err) => reason = format!("{err}; "),
        }
    }
    let python = find_python().map_err(|err| Error::msg(format!("{reason}{err}")))?;
    let create = processes.run(
        &python,
        &["-m".into(), "venv".into(), venv.to_string_lossy().into()],
        None,
    )?;
    if create.status != 0 {
        return Err(Error::msg(format!(
            "{reason}failed to create {label} virtualenv: {}",
            create.stderr
        )));
    }
    Ok(false)
}

fn pip_install(
    processes: &dyn ProcessRunner,
    venv: &Path,
    packages: &[String],
    label: &str,
) -> Result<()> {
    let mut args = vec!["install".to_string()];
    args.extend_from_slice(packages);
    let install = processes.run(&venv_bin(venv, "pip").to_string_lossy(), &args, None)?;
    if install.status != 0 {
        return Err(Error::msg(format!(
            "failed to install {label}: {}",
            install.stderr
        )));
    }
    Ok(())
}

fn python_runner(spec: &RunnerSpec, dest: PathBuf, binary: PathBuf) -> Result<InstalledRunner> {
    if !binary.exists() {
        return Err(Error::NotFound(binary));
    }
    Ok(InstalledRunner {
        id: spec.id.clone(),
        name: spec.name.clone(),
        version: spec.version.clone(),
        formats: spec.formats.clone(),
        install_dir: dest,
        binary,
    })
}

const AUDIO_READY: &str = "packages-ready";

/// Adds the pinned packages to an older MLX-Audio environment.
pub fn refresh_audio(runner: &InstalledRunner, processes: &dyn ProcessRunner) -> Result<()> {
    let marker = runner.install_dir.join(AUDIO_READY);
    if marker.exists() {
        return Ok(());
    }
    let venv = runner.install_dir.join("venv");
    let pip = venv_bin(&venv, "pip");
    let install = processes.run(
        &pip.to_string_lossy(),
        &[
            "install".into(),
            format!("mlx-audio[stt,tts]=={}", crate::catalog::MLX_AUDIO_VERSION),
            "phonemizer-fork".into(),
            "espeakng-loader".into(),
        ],
        None,
    )?;
    if install.status != 0 {
        return Err(Error::msg(format!(
            "failed to update MLX-Audio: {}",
            install.stderr
        )));
    }
    std::fs::write(marker, crate::catalog::MLX_AUDIO_VERSION)?;
    Ok(())
}

fn install_kokoro(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    processes: &dyn ProcessRunner,
    spec: &RunnerSpec,
) -> Result<InstalledRunner> {
    let dest = paths.runner_dir(&spec.id, &spec.version);
    std::fs::create_dir_all(&dest)?;
    let venv = dest.join("venv");
    let binary = venv_bin(&venv, "mlx_audio.tts.generate");
    if binary.exists() && venv_bin(&venv, "python").exists() {
        let runner = python_runner(spec, dest, binary)?;
        if outdated(&runner, spec) {
            let marker = runner.install_dir.join(AUDIO_READY);
            if marker.exists() {
                std::fs::remove_file(marker)?;
            }
            refresh_audio(&runner, processes)?;
        }
        return Ok(runner);
    }
    let managed = create_venv(
        paths,
        downloader,
        processes,
        &venv,
        "Kokoro",
        crate::python_env::desktop(),
    )?;
    let misaki = if managed {
        "misaki[en]==0.9.4"
    } else {
        "misaki"
    };
    let mut packages = vec![
        format!("mlx-audio[stt,tts]=={}", crate::catalog::MLX_AUDIO_VERSION),
        misaki.to_string(),
        "num2words".to_string(),
        "spacy".to_string(),
        "espeakng-loader".to_string(),
    ];
    if !managed {
        packages.push("phonemizer".into());
    }
    pip_install(processes, &venv, &packages, "Kokoro")?;
    let venv_python = venv_bin(&venv, "python");
    let model = processes.run(
        &venv_python.to_string_lossy(),
        &[
            "-m".into(),
            "spacy".into(),
            "download".into(),
            "en_core_web_sm".into(),
        ],
        None,
    )?;
    if model.status != 0 {
        return Err(Error::msg(format!(
            "failed to install the English speech model used by Kokoro: {}",
            model.stderr
        )));
    }
    let runner = python_runner(spec, dest, binary)?;
    std::fs::write(
        runner.install_dir.join(AUDIO_READY),
        crate::catalog::MLX_AUDIO_VERSION,
    )?;
    Ok(runner)
}

fn install_mlx(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    processes: &dyn ProcessRunner,
    spec: &RunnerSpec,
) -> Result<InstalledRunner> {
    let dest = paths.runner_dir(&spec.id, &spec.version);
    std::fs::create_dir_all(&dest)?;
    let venv = dest.join("venv");
    create_venv(
        paths,
        downloader,
        processes,
        &venv,
        "MLX",
        crate::python_env::desktop(),
    )?;
    let lm = format!("mlx-lm=={}", crate::catalog::MLX_LM_VERSION);
    let vlm = format!("mlx-vlm=={}", crate::catalog::MLX_VLM_VERSION);
    pip_install(processes, &venv, std::slice::from_ref(&lm), "mlx-lm")?;
    pip_install(processes, &venv, &[lm, vlm], "mlx-vlm")?;
    python_runner(spec, dest, venv_bin(&venv, "mlx_lm.generate"))
}

/// Adds MLX-VLM to an older MLX environment when a model needs it.
pub fn refresh_mlx(
    runner: &InstalledRunner,
    model: &crate::models::InstalledModel,
    processes: &dyn ProcessRunner,
) -> Result<()> {
    let venv = runner.install_dir.join("venv");
    let binary = venv_bin(&venv, "mlx_vlm.generate");
    if binary.exists() || !venv.is_dir() || !crate::generate::mlx_uses_vlm(model) {
        return Ok(());
    }
    let _one = crate::python_env::installing();
    if binary.exists() {
        return Ok(());
    }
    pip_install(
        processes,
        &venv,
        &[
            format!("mlx-lm=={}", crate::catalog::MLX_LM_VERSION),
            format!("mlx-vlm=={}", crate::catalog::MLX_VLM_VERSION),
        ],
        "mlx-vlm",
    )
}

fn install_mflux(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    processes: &dyn ProcessRunner,
    spec: &RunnerSpec,
) -> Result<InstalledRunner> {
    let dest = paths.runner_dir(&spec.id, &spec.version);
    std::fs::create_dir_all(&dest)?;
    let venv = dest.join("venv");
    create_venv(
        paths,
        downloader,
        processes,
        &venv,
        "mflux",
        crate::python_env::desktop(),
    )?;
    pip_install(
        processes,
        &venv,
        &[format!("mflux=={}", spec.version)],
        "mflux",
    )?;
    python_runner(spec, dest, venv_bin(&venv, "mflux-generate-flux2"))
}

fn find_python() -> Result<String> {
    for candidate in [
        "/opt/homebrew/bin/python3.13",
        "/opt/homebrew/bin/python3.14",
        "/opt/homebrew/bin/python3.12",
        "python3.13",
        "python3.14",
        "python3.12",
        "python3",
        #[cfg(windows)]
        "python",
    ] {
        if candidate.contains('/') {
            if std::path::Path::new(candidate).exists() {
                return Ok(candidate.to_string());
            }
        } else if which(candidate) {
            return Ok(candidate.to_string());
        }
    }
    Err(Error::msg("Python 3 is required to install the MLX runner"))
}

fn which(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                if dir.join(name).exists() {
                    return true;
                }
                #[cfg(windows)]
                {
                    if !name.to_ascii_lowercase().ends_with(".exe")
                        && dir.join(format!("{name}.exe")).exists()
                    {
                        return true;
                    }
                }
                false
            })
        })
        .unwrap_or(false)
}

fn hide_windows_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn install_cudart(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    url: Option<String>,
    dest: &Path,
) -> Result<()> {
    let Some(url) = url else {
        return Ok(());
    };
    let filename = url.rsplit('/').next().unwrap_or("cudart.zip");
    let archive = paths.downloads_dir().join(filename);
    if !archive.exists() {
        downloader.download(&url, &archive)?;
    }
    extract_archive(&archive, dest)?;
    Ok(())
}

pub fn sibling_python(binary: &Path) -> Result<PathBuf> {
    let dir = binary
        .parent()
        .ok_or_else(|| Error::msg("runner directory is missing"))?;
    #[cfg(windows)]
    {
        let exe = dir.join("python.exe");
        if exe.exists() {
            return Ok(exe);
        }
    }
    let python = dir.join("python");
    if python.exists() {
        Ok(python)
    } else {
        Err(Error::NotFound(python))
    }
}

fn venv_bin(venv: &std::path::Path, name: &str) -> PathBuf {
    #[cfg(windows)]
    {
        venv.join("Scripts").join(format!("{name}.exe"))
    }
    #[cfg(not(windows))]
    {
        venv.join("bin").join(name)
    }
}

pub(crate) fn make_executable(path: &std::path::Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(path)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(path, perms)?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_runners_offer_an_update() {
        let dir = tempfile::tempdir().unwrap();
        let spec = runner_by_id("llama.cpp").unwrap();
        let mut runner = InstalledRunner {
            id: spec.id.clone(),
            name: spec.name.clone(),
            version: spec.version.clone(),
            formats: spec.formats.clone(),
            install_dir: dir.path().into(),
            binary: dir.path().join("bin"),
        };
        assert!(!outdated(&runner, &spec));
        runner.version = "b1".into();
        assert!(outdated(&runner, &spec));
        assert!(!outdated(&runner, &runner_by_id("mock").unwrap()));

        let mlx = runner_by_id("mlx").unwrap();
        runner.version = mlx.version.clone();
        assert!(!outdated(&runner, &mlx));
        let site = dir.path().join("venv/lib/python3.12/site-packages");
        std::fs::create_dir_all(site.join(format!(
            "mlx_lm-{}.dist-info",
            crate::catalog::MLX_LM_VERSION
        )))
        .unwrap();
        assert!(!outdated(&runner, &mlx));
        std::fs::create_dir_all(site.join("mlx_vlm-0.0.1.dist-info")).unwrap();
        assert!(outdated(&runner, &mlx));
    }
    use crate::catalog::{llama_cpp_url, LLAMA_CPP_VERSION};
    use crate::fetch::Downloader;
    use crate::hardware::{GpuInfo, HardwareInfo};
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use tar::Builder;
    use tempfile::tempdir;

    #[cfg(windows)]
    fn windows_python() -> String {
        let mut candidates = Vec::new();
        if let Some(home) = std::env::var_os("USERPROFILE") {
            let versions = PathBuf::from(home)
                .join(".pyenv")
                .join("pyenv-win")
                .join("versions");
            if let Ok(entries) = std::fs::read_dir(versions) {
                for entry in entries.flatten() {
                    candidates.push(entry.path().join("python.exe"));
                }
            }
        }
        if let Some(path) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path) {
                candidates.push(dir.join("python.exe"));
            }
        }
        for candidate in candidates {
            if !candidate.is_file() {
                continue;
            }
            if candidate
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("windowsapps")
            {
                continue;
            }
            let ok = Command::new(&candidate)
                .args(["-c", "import sys"])
                .status()
                .map(|status| status.success())
                .unwrap_or(false);
            if ok {
                return candidate.to_string_lossy().into_owned();
            }
        }
        panic!("a working Python interpreter is required for this test");
    }

    struct FakeDownloader {
        files: HashMap<String, Vec<u8>>,
    }

    impl Downloader for FakeDownloader {
        fn download(&self, url: &str, dest: &std::path::Path) -> Result<u64> {
            let bytes = self
                .files
                .get(url)
                .ok_or_else(|| Error::msg(format!("no fixture for {url}")))?;
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(dest, bytes)?;
            Ok(bytes.len() as u64)
        }
    }

    struct FakeProcess {
        calls: Mutex<Vec<String>>,
        create_binary: bool,
    }

    impl ProcessRunner for FakeProcess {
        fn run_env(
            &self,
            program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            _env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("{program} {}", args.join(" ")));
            if args.iter().any(|arg| arg == "venv") {
                let venv = PathBuf::from(args.last().unwrap());
                let bindir = if cfg!(windows) {
                    venv.join("Scripts")
                } else {
                    venv.join("bin")
                };
                let suffix = if cfg!(windows) { ".exe" } else { "" };
                std::fs::create_dir_all(&bindir)?;
                if self.create_binary {
                    std::fs::write(bindir.join(format!("pip{suffix}")), b"pip")?;
                    std::fs::write(bindir.join(format!("python{suffix}")), b"python")?;
                    std::fs::write(bindir.join(format!("mlx_lm.generate{suffix}")), b"mlx")?;
                    std::fs::write(
                        bindir.join(format!("mflux-generate-flux2{suffix}")),
                        b"mflux",
                    )?;
                    std::fs::write(
                        bindir.join(format!("mlx_audio.tts.generate{suffix}")),
                        b"tts",
                    )?;
                }
            }
            Ok(ProcessOutput {
                status: 0,
                stdout: String::new(),
                stderr: String::new(),
            })
        }
    }

    fn apple() -> HardwareInfo {
        HardwareInfo {
            os: "macos".into(),
            arch: "aarch64".into(),
            cpu_brand: "Apple M5 Max".into(),
            cpu_cores: 18,
            ram_bytes: 1,
            apple_silicon: true,
            gpu: Some(GpuInfo {
                name: "Apple M5 Max".into(),
                metal: true,
                cores: Some(40),
                id: "0".into(),
                memory_bytes: None,
            }),
            gpus: Vec::new(),
        }
    }

    fn llama_archive() -> Vec<u8> {
        let mut encoded = Vec::new();
        {
            let encoder = GzEncoder::new(&mut encoded, Compression::default());
            let mut builder = Builder::new(encoder);
            let mut header = tar::Header::new_gnu();
            let data = b"#!/bin/sh\necho ok\n";
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder
                .append_data(&mut header, "llama-b13721/llama-cli", &data[..])
                .unwrap();
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder
                .append_data(&mut header, "llama-b13721/llama-completion", &data[..])
                .unwrap();
            builder.finish().unwrap();
        }
        encoded
    }

    #[test]
    fn lists_and_installs_llama_cpp_from_fixture() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let url = llama_cpp_url("macos", "aarch64", LLAMA_CPP_VERSION).unwrap();
        let downloader = FakeDownloader {
            files: HashMap::from([(url, llama_archive())]),
        };
        let processes = FakeProcess {
            calls: Mutex::new(Vec::new()),
            create_binary: true,
        };
        let listed = list_runners(&paths, &apple(), "mlx").unwrap();
        assert_eq!(listed.len(), 6);
        assert!(listed.iter().any(|item| item.spec.id == "mock"));
        assert!(listed
            .iter()
            .any(|item| item.spec.id == "mlx" && item.recommended));
        let installed =
            install_runner(&paths, &apple(), &downloader, &processes, "llama.cpp").unwrap();
        assert!(installed.binary.ends_with("llama-completion"));
        let reinstalled =
            install_runner(&paths, &apple(), &downloader, &processes, "llama.cpp").unwrap();
        assert_eq!(reinstalled.id, "llama.cpp");
        let again = list_runners(&paths, &apple(), "mlx").unwrap();
        assert!(again
            .iter()
            .any(|item| item.spec.id == "llama.cpp" && item.installed));
        assert!(installed_runner(&load_installed(&paths).unwrap(), "llama.cpp").is_ok());
        assert!(installed_runner(&[], "llama.cpp").is_err());
    }

    #[test]
    fn installs_mlx_with_fake_python_tools() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let downloader = FakeDownloader {
            files: HashMap::new(),
        };
        let processes = FakeProcess {
            calls: Mutex::new(Vec::new()),
            create_binary: true,
        };
        let installed = install_runner(&paths, &apple(), &downloader, &processes, "mlx").unwrap();
        assert!(installed
            .binary
            .to_string_lossy()
            .contains("mlx_lm.generate"));
        assert!(!processes.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn rejects_unknown_and_non_apple_mlx() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let downloader = FakeDownloader {
            files: HashMap::new(),
        };
        let processes = FakeProcess {
            calls: Mutex::new(Vec::new()),
            create_binary: false,
        };
        assert!(install_runner(&paths, &apple(), &downloader, &processes, "nope").is_err());
        let mut intel = apple();
        intel.apple_silicon = false;
        intel.os = "linux".into();
        assert!(install_runner(&paths, &intel, &downloader, &processes, "mlx").is_err());
        let listed = list_runners(&paths, &intel, "llama.cpp").unwrap();
        let mlx = listed.iter().find(|item| item.spec.id == "mlx").unwrap();
        assert!(!mlx.supported);
    }

    #[test]
    fn mlx_install_fails_when_binary_missing() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let downloader = FakeDownloader {
            files: HashMap::new(),
        };
        let processes = FakeProcess {
            calls: Mutex::new(Vec::new()),
            create_binary: false,
        };
        assert!(install_runner(&paths, &apple(), &downloader, &processes, "mlx").is_err());
    }

    #[test]
    fn std_process_runner_captures_output() {
        let dir = tempdir().unwrap();
        #[cfg(unix)]
        let output = StdProcessRunner
            .run("pwd", &[], Some(&dir.path().to_path_buf()))
            .unwrap();
        #[cfg(windows)]
        let output = StdProcessRunner
            .run(
                "cmd",
                &["/C".into(), "cd".into()],
                Some(&dir.path().to_path_buf()),
            )
            .unwrap();
        assert_eq!(output.status, 0);
        let expected = dir.path().canonicalize().unwrap();
        let actual = PathBuf::from(output.stdout.trim()).canonicalize().unwrap();
        assert_eq!(actual, expected);
        #[cfg(unix)]
        let env_output = StdProcessRunner
            .run_env(
                "/usr/bin/printenv",
                &["STORYLOOM_TEST_ENV".into()],
                None,
                &[("STORYLOOM_TEST_ENV".into(), "offline-ok".into())],
            )
            .unwrap();
        #[cfg(windows)]
        let env_output = StdProcessRunner
            .run_env(
                "powershell",
                &[
                    "-NoProfile".into(),
                    "-Command".into(),
                    "Write-Output $env:STORYLOOM_TEST_ENV".into(),
                ],
                None,
                &[("STORYLOOM_TEST_ENV".into(), "offline-ok".into())],
            )
            .unwrap();
        assert_eq!(env_output.status, 0);
        assert_eq!(env_output.stdout.trim(), "offline-ok");
    }

    struct StatusProcess {
        fail_venv: bool,
        fail_pip: bool,
    }

    impl ProcessRunner for StatusProcess {
        fn run_env(
            &self,
            _program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            _env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            if args.iter().any(|arg| arg == "venv") {
                return Ok(ProcessOutput {
                    status: if self.fail_venv { 1 } else { 0 },
                    stdout: String::new(),
                    stderr: "venv failed".into(),
                });
            }
            Ok(ProcessOutput {
                status: if self.fail_pip { 1 } else { 0 },
                stdout: String::new(),
                stderr: "pip failed".into(),
            })
        }
    }

    #[test]
    fn mlx_install_reports_venv_and_pip_failures() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let downloader = FakeDownloader {
            files: HashMap::new(),
        };
        assert!(install_runner(
            &paths,
            &apple(),
            &downloader,
            &StatusProcess {
                fail_venv: true,
                fail_pip: false,
            },
            "mlx"
        )
        .unwrap_err()
        .to_string()
        .contains("virtualenv"));
        assert!(install_runner(
            &paths,
            &apple(),
            &downloader,
            &StatusProcess {
                fail_venv: false,
                fail_pip: true,
            },
            "mlx"
        )
        .unwrap_err()
        .to_string()
        .contains("mlx-lm"));
        assert!(!which("definitely-not-a-storyloom-binary"));
        let _ = find_python().unwrap();
    }

    #[test]
    fn std_process_streams_chunks_and_env() {
        let runner = StdProcessRunner;
        let mut chunks = Vec::new();
        #[cfg(unix)]
        let streamed = runner
            .run_stream_env(
                "/bin/sh",
                &[
                    "-c".into(),
                    "printf 'ab'; printf 'cd'; printf '%s' \"$STORYLOOM_STREAM_MARK\"".into(),
                ],
                None,
                &[("STORYLOOM_STREAM_MARK".into(), "ef".into())],
                &NeverCancel,
                &mut |chunk| {
                    chunks.push(chunk.to_string());
                    Ok(())
                },
            )
            .unwrap();
        #[cfg(windows)]
        let streamed = runner
            .run_stream_env(
                &windows_python(),
                &[
                    "-c".into(),
                    "import os,sys; sys.stdout.write('ab'); sys.stdout.write('cd'); sys.stdout.write(os.environ.get('STORYLOOM_STREAM_MARK',''))".into(),
                ],
                None,
                &[("STORYLOOM_STREAM_MARK".into(), "ef".into())],
                &NeverCancel,
                &mut |chunk| {
                    chunks.push(chunk.to_string());
                    Ok(())
                },
            )
            .unwrap();
        assert!(!streamed.stopped);
        assert_eq!(streamed.output.status, 0);
        assert_eq!(streamed.output.stdout, "abcdef");
        assert_eq!(chunks.concat(), "abcdef");
        assert!(runner
            .run_stream_env(
                "/tmp/storyloom-missing-stream-bin",
                &[],
                None,
                &[],
                &NeverCancel,
                &mut |_| Ok(()),
            )
            .is_err());
    }

    #[test]
    fn std_process_stop_kills_a_running_command() {
        let dir = tempfile::tempdir().unwrap();
        let stop = dir.path().join("generate.stop");
        let runner = StdProcessRunner;
        let started = std::time::Instant::now();
        let stop_for_thread = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(80));
            request_stop(&stop_for_thread).unwrap();
        });
        #[cfg(unix)]
        let streamed = runner
            .run_stream_env(
                "/bin/sh",
                &[
                    "-c".into(),
                    "printf start; exec sleep 5; printf done".into(),
                ],
                None,
                &[],
                &PathCancel { path: stop.clone() },
                &mut |_| Ok(()),
            )
            .unwrap();
        #[cfg(windows)]
        let streamed = runner
            .run_stream_env(
                &windows_python(),
                &[
                    "-c".into(),
                    "import sys,time; sys.stdout.write('start'); sys.stdout.flush(); time.sleep(5); sys.stdout.write('done')".into(),
                ],
                None,
                &[],
                &PathCancel { path: stop.clone() },
                &mut |_| Ok(()),
            )
            .unwrap();
        assert!(streamed.stopped);
        assert!(started.elapsed() < std::time::Duration::from_secs(3));
        assert!(!streamed.output.stdout.contains("done"));
        clear_stop(&stop).unwrap();
        clear_stop(&stop).unwrap();
        request_stop(&stop).unwrap();
        #[cfg(unix)]
        let already = runner
            .run_stream_env(
                "/bin/sh",
                &["-c".into(), "printf late".into()],
                None,
                &[],
                &PathCancel { path: stop },
                &mut |_| Ok(()),
            )
            .unwrap();
        #[cfg(windows)]
        let already = runner
            .run_stream_env(
                &windows_python(),
                &["-c".into(), "print('late')".into()],
                None,
                &[],
                &PathCancel { path: stop },
                &mut |_| Ok(()),
            )
            .unwrap();
        assert!(already.stopped);
        assert!(already.output.stdout.is_empty());
    }

    #[test]
    fn default_stream_falls_back_and_honors_cancel() {
        struct Once;
        impl ProcessRunner for Once {
            fn run_env(
                &self,
                _program: &str,
                _args: &[String],
                _cwd: Option<&PathBuf>,
                _env: &[(String, String)],
            ) -> Result<ProcessOutput> {
                Ok(ProcessOutput {
                    status: 0,
                    stdout: "once".into(),
                    stderr: String::new(),
                })
            }
        }
        let mut seen = String::new();
        let output = Once
            .run_stream_env("/bin/true", &[], None, &[], &NeverCancel, &mut |chunk| {
                seen.push_str(chunk);
                Ok(())
            })
            .unwrap();
        assert_eq!(seen, "once");
        assert_eq!(output.output.stdout, "once");
        let dir = tempfile::tempdir().unwrap();
        let stop = dir.path().join("stop");
        request_stop(&stop).unwrap();
        let cancelled = Once
            .run_stream_env(
                "/bin/true",
                &[],
                None,
                &[],
                &PathCancel { path: stop },
                &mut |_| Ok(()),
            )
            .unwrap();
        assert!(cancelled.stopped);
        let missing_parent = PathBuf::from("/tmp/storyloom-stop-missing-parent-dir/stop");
        let _ = std::fs::remove_dir_all("/tmp/storyloom-stop-missing-parent-dir");
        request_stop(&missing_parent).unwrap();
        clear_stop(&missing_parent).unwrap();
        let _ = std::fs::remove_dir_all("/tmp/storyloom-stop-missing-parent-dir");
    }

    #[test]
    fn stream_callback_error_stops_the_child() {
        let runner = StdProcessRunner;
        #[cfg(unix)]
        let err = runner
            .run_stream_env(
                "/bin/sh",
                &["-c".into(), "printf boom; sleep 2".into()],
                None,
                &[],
                &NeverCancel,
                &mut |_| Err(Error::msg("callback failed")),
            )
            .unwrap_err();
        #[cfg(windows)]
        let err = runner
            .run_stream_env(
                &windows_python(),
                &[
                    "-c".into(),
                    "import sys,time; sys.stdout.write('boom'); sys.stdout.flush(); time.sleep(2)"
                        .into(),
                ],
                None,
                &[],
                &NeverCancel,
                &mut |_| Err(Error::msg("callback failed")),
            )
            .unwrap_err();
        assert!(err.to_string().contains("callback failed"));
    }

    #[test]
    fn stream_emits_split_utf8() {
        let runner = StdProcessRunner;
        #[cfg(unix)]
        let streamed = runner
            .run_stream_env(
                "/bin/sh",
                &["-c".into(), "printf '\\303\\251'".into()],
                None,
                &[],
                &NeverCancel,
                &mut |_| Ok(()),
            )
            .unwrap();
        #[cfg(windows)]
        let streamed = runner
            .run_stream_env(
                &windows_python(),
                &[
                    "-c".into(),
                    "import sys; sys.stdout.buffer.write(bytes([0xc3,0xa9])); sys.stdout.buffer.flush()".into(),
                ],
                None,
                &[],
                &NeverCancel,
                &mut |_| Ok(()),
            )
            .unwrap();
        assert_eq!(streamed.output.stdout, "é");
    }

    fn sd_archive() -> Vec<u8> {
        let mut encoded = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut encoded));
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("sd-cli", options).unwrap();
            use std::io::Write;
            zip.write_all(b"sd").unwrap();
            zip.finish().unwrap();
        }
        encoded
    }

    #[test]
    fn installs_image_and_audio_runners() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let url =
            crate::catalog::sd_cpp_url("macos", "aarch64", crate::catalog::SD_CPP_VERSION).unwrap();
        let downloader = FakeDownloader {
            files: HashMap::from([(url, sd_archive())]),
        };
        let processes = FakeProcess {
            calls: Mutex::new(Vec::new()),
            create_binary: true,
        };
        let image = install_runner(
            &paths,
            &apple(),
            &downloader,
            &processes,
            "stable-diffusion.cpp",
        )
        .unwrap();
        assert!(image.binary.ends_with("sd-cli"));
        let reused = install_runner(
            &paths,
            &apple(),
            &downloader,
            &processes,
            "stable-diffusion.cpp",
        )
        .unwrap();
        assert_eq!(reused.id, "stable-diffusion.cpp");
        let audio = install_runner(&paths, &apple(), &downloader, &processes, "kokoro").unwrap();
        assert!(audio
            .binary
            .to_string_lossy()
            .contains("mlx_audio.tts.generate"));
        let audio_again =
            install_runner(&paths, &apple(), &downloader, &processes, "kokoro").unwrap();
        assert_eq!(audio_again.id, "kokoro");
        std::fs::create_dir_all(
            audio
                .install_dir
                .join("venv/lib/python3.12/site-packages/mlx_audio-0.0.1.dist-info"),
        )
        .unwrap();
        std::fs::write(audio.install_dir.join(AUDIO_READY), "0.0.1").unwrap();
        install_runner(&paths, &apple(), &downloader, &processes, "kokoro").unwrap();
        assert_eq!(
            std::fs::read_to_string(audio.install_dir.join(AUDIO_READY)).unwrap(),
            crate::catalog::MLX_AUDIO_VERSION
        );
        let mut intel = apple();
        intel.apple_silicon = false;
        assert!(install_runner(&paths, &intel, &downloader, &processes, "kokoro").is_err());
        let other = tempdir().unwrap();
        let other_paths = AppPaths::from_home(other.path());
        let mut missing = apple();
        missing.os = "linux".into();
        missing.arch = "aarch64".into();
        assert!(install_runner(
            &other_paths,
            &missing,
            &downloader,
            &processes,
            "stable-diffusion.cpp"
        )
        .is_err());
    }

    #[test]
    fn installs_mflux_once_and_refreshes_old_audio() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let downloader = FakeDownloader {
            files: HashMap::new(),
        };
        let processes = FakeProcess {
            calls: Mutex::new(Vec::new()),
            create_binary: true,
        };
        let mflux = ensure_runner(&paths, &apple(), &downloader, &processes, "mflux").unwrap();
        assert!(mflux
            .binary
            .to_string_lossy()
            .contains("mflux-generate-flux2"));
        let calls = processes.calls.lock().unwrap().len();
        ensure_runner(&paths, &apple(), &downloader, &processes, "mflux").unwrap();
        assert_eq!(processes.calls.lock().unwrap().len(), calls);
        assert!(processes.calls.lock().unwrap()[calls - 1].contains("mflux==0.25.0"));
        std::fs::remove_file(&mflux.binary).unwrap();
        ensure_runner(&paths, &apple(), &downloader, &processes, "mflux").unwrap();
        assert!(mflux.binary.exists());

        let audio = install_runner(&paths, &apple(), &downloader, &processes, "kokoro").unwrap();
        refresh_audio(&audio, &processes).unwrap();
        let marker = audio.install_dir.join(AUDIO_READY);
        std::fs::remove_file(&marker).unwrap();
        let failing = StatusProcess {
            fail_venv: false,
            fail_pip: true,
        };
        assert!(refresh_audio(&audio, &failing).is_err());
        refresh_audio(&audio, &processes).unwrap();
        assert!(marker.exists());

        let mlx = install_runner(&paths, &apple(), &downloader, &processes, "mlx").unwrap();
        let folder = dir.path().join("qwen");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("config.json"), r#"{"model_type":"qwen4"}"#).unwrap();
        let model = crate::model_runtime::tests::installed(ModelFormat::Mlx, &folder);
        assert!(refresh_mlx(&mlx, &model, &failing).is_err());
        refresh_mlx(&mlx, &model, &processes).unwrap();
        std::fs::write(
            venv_bin(&mlx.install_dir.join("venv"), "mlx_vlm.generate"),
            b"x",
        )
        .unwrap();
        refresh_mlx(&mlx, &model, &failing).unwrap();

        let venv = dir.path().join("fallback");
        assert!(!create_venv(&paths, &downloader, &processes, &venv, "MLX", true).unwrap());
        let uv = paths
            .runners_dir()
            .join("python")
            .join(format!("uv-{}", crate::python_env::UV_VERSION))
            .join(if cfg!(windows) { "uv.exe" } else { "uv" });
        std::fs::create_dir_all(uv.parent().unwrap()).unwrap();
        std::fs::write(uv, b"uv").unwrap();
        assert!(create_venv(&paths, &downloader, &processes, &venv, "MLX", true).unwrap());
    }

    #[test]
    fn kokoro_install_fails_without_binary() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let downloader = FakeDownloader {
            files: HashMap::new(),
        };
        let processes = FakeProcess {
            calls: Mutex::new(Vec::new()),
            create_binary: false,
        };
        assert!(install_runner(&paths, &apple(), &downloader, &processes, "kokoro").is_err());
    }
}

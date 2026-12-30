use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::paths::AppPaths;
use crate::runners::ProcessRunner;

#[cfg(target_os = "macos")]
const SPEECH_SOURCE: &str = include_str!("transcribe.swift");

const SPEECH_PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>ai.storyloom.speech</string>
  <key>CFBundleName</key>
  <string>storyloom-speech</string>
  <key>CFBundleExecutable</key>
  <string>transcribe</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>LSBackgroundOnly</key>
  <true/>
  <key>NSSpeechRecognitionUsageDescription</key>
  <string>Storyloom transcribes audio you attach, on this Mac.</string>
</dict>
</plist>
"#;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeechResult {
    pub text: String,
    pub path: PathBuf,
    pub engine: String,
    pub offline: bool,
}

pub fn transcribe(
    paths: &AppPaths,
    processes: &dyn ProcessRunner,
    audio: &Path,
) -> Result<SpeechResult> {
    os_transcribe(paths, processes, audio, "en-US")
}

pub fn os_transcribe(
    paths: &AppPaths,
    processes: &dyn ProcessRunner,
    audio: &Path,
    language: &str,
) -> Result<SpeechResult> {
    if !audio.is_file() {
        return Err(Error::NotFound(audio.to_path_buf()));
    }
    #[cfg(windows)]
    {
        return transcribe_windows(paths, processes, audio, language);
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (paths, processes, language);
        return Err(Error::Unsupported(
            "OS speech-to-text is available on macOS and Windows".into(),
        ));
    }
    #[cfg(target_os = "macos")]
    {
        paths.ensure_layout()?;
        let app = ensure_helper(paths, processes)?;
        let result_path = paths.outputs_dir().join("speech-result.txt");
        let _ = std::fs::remove_file(&result_path);
        let ran = processes.run(
            "/usr/bin/open",
            &[
                "-W".into(),
                "-n".into(),
                app.to_string_lossy().into(),
                "--args".into(),
                audio.to_string_lossy().into(),
                speech_locale(language).into(),
                result_path.to_string_lossy().into(),
            ],
            None,
        )?;
        let text = std::fs::read_to_string(&result_path)
            .unwrap_or_else(|_| "speech error: no result".into());
        let trimmed = text.trim().to_string();
        if trimmed == "speech recognition is not authorized"
            || ran.status != 0 && trimmed.is_empty()
        {
            return Err(Error::msg(
                "OS speech-to-text needs Speech Recognition permission. If OS speech-to-text is not enough, a small local model or an API can come later.",
            ));
        }
        if trimmed.is_empty()
            || trimmed == "speech recognizer unavailable"
            || trimmed == "speech recognition timed out"
            || trimmed.starts_with("speech error: ")
        {
            return Err(Error::msg(if trimmed.is_empty() {
                OS_NO_SPEECH.into()
            } else {
                trimmed
            }));
        }
        Ok(SpeechResult {
            text: trimmed,
            path: audio.to_path_buf(),
            engine: "macos-speech".into(),
            offline: true,
        })
    }
}

#[cfg(any(windows, test))]
const WINDOWS_SPEECH_SCRIPT: &str = r#"param($Audio, $Locale, $Out)
Add-Type -AssemblyName System.Speech
try {
  $installed = [System.Speech.Recognition.SpeechRecognitionEngine]::InstalledRecognizers()
  $recognizer = $installed | Where-Object { $_.Culture.Name -eq $Locale } | Select-Object -First 1
  if ($null -eq $recognizer) {
    $language = $Locale.Split('-')[0]
    $recognizer = $installed | Where-Object { $_.Culture.TwoLetterISOLanguageName -eq $language } | Select-Object -First 1
  }
  if ($null -eq $recognizer) { throw "speech recognizer unavailable" }
  $engine = New-Object System.Speech.Recognition.SpeechRecognitionEngine($recognizer)
  $engine.SetInputToWaveFile($Audio)
  $engine.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar))
  $parts = @()
  while ($true) {
    try { $result = $engine.Recognize() } catch { break }
    if ($null -eq $result) { break }
    if (-not [string]::IsNullOrWhiteSpace($result.Text)) { $parts += $result.Text.Trim() }
  }
  $engine.Dispose()
  $text = $parts -join ' '
  [System.IO.File]::WriteAllText($Out, $text)
  Write-Output $text
} catch {
  Set-Content -Path $Out -Value $_.Exception.Message -Encoding UTF8
  exit 5
}
"#;

#[cfg(any(windows, test))]
fn transcribe_windows(
    paths: &AppPaths,
    processes: &dyn ProcessRunner,
    audio: &Path,
    language: &str,
) -> Result<SpeechResult> {
    paths.ensure_layout()?;
    std::fs::create_dir_all(paths.speech_dir())?;
    let script = paths.speech_dir().join("transcribe.ps1");
    if std::fs::read_to_string(&script).ok().as_deref() != Some(WINDOWS_SPEECH_SCRIPT) {
        std::fs::write(&script, WINDOWS_SPEECH_SCRIPT)?;
    }
    let result_path = paths.outputs_dir().join("speech-result.txt");
    let _ = std::fs::remove_file(&result_path);
    let ran = processes.run(
        "powershell",
        &[
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-ExecutionPolicy".into(),
            "Bypass".into(),
            "-File".into(),
            script.to_string_lossy().into(),
            audio.to_string_lossy().into(),
            speech_locale(language).into(),
            result_path.to_string_lossy().into(),
        ],
        None,
    )?;
    let written = std::fs::read_to_string(&result_path);
    let text = written.as_deref().unwrap_or_default();
    let trimmed = text
        .trim()
        .trim_start_matches('\u{feff}')
        .trim()
        .to_string();
    if trimmed.is_empty() {
        if ran.status != 0 || written.is_err() {
            return Err(Error::msg(format!(
                "OS speech-to-text failed: {}",
                ran.stderr.trim()
            )));
        }
        return Err(Error::msg(OS_NO_SPEECH));
    }
    if ran.status != 0 || trimmed == "speech recognizer unavailable" {
        return Err(Error::msg(trimmed));
    }
    Ok(SpeechResult {
        text: trimmed,
        path: audio.to_path_buf(),
        engine: "windows-speech".into(),
        offline: true,
    })
}

#[cfg(target_os = "macos")]
const BUNDLED_HELPER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/transcribe"));

#[cfg(target_os = "macos")]
fn ensure_helper(paths: &AppPaths, processes: &dyn ProcessRunner) -> Result<PathBuf> {
    install_helper(
        paths,
        processes,
        if cfg!(test) { &[] } else { BUNDLED_HELPER },
    )
}

#[cfg(target_os = "macos")]
fn install_helper(
    paths: &AppPaths,
    processes: &dyn ProcessRunner,
    bundled: &[u8],
) -> Result<PathBuf> {
    let app = paths.speech_dir().join("StoryloomSpeech.app");
    let macos = app.join("Contents/MacOS");
    let binary = macos.join("transcribe");
    let source = paths.speech_dir().join("transcribe.swift");
    let plist = app.join("Contents/Info.plist");
    std::fs::create_dir_all(&macos)?;
    let source_changed = std::fs::read_to_string(&source).ok().as_deref() != Some(SPEECH_SOURCE);
    if source_changed {
        std::fs::write(&source, SPEECH_SOURCE)?;
    }
    std::fs::write(&plist, SPEECH_PLIST)?;
    if source_changed || !binary.exists() {
        if bundled.is_empty() {
            let compiled = processes.run(
                "swiftc",
                &[
                    "-O".into(),
                    "-o".into(),
                    binary.to_string_lossy().into(),
                    source.to_string_lossy().into(),
                ],
                None,
            )?;
            if compiled.status != 0 || !binary.exists() {
                return Err(Error::msg(format!(
                    "failed to build the OS speech helper: {}",
                    compiled.stderr.trim()
                )));
            }
        } else {
            let _ = std::fs::remove_file(&binary);
            std::fs::write(&binary, bundled)?;
            crate::runners::make_executable(&binary)?;
        }
        let signed = processes.run(
            "codesign",
            &[
                "-s".into(),
                "-".into(),
                "-f".into(),
                "--deep".into(),
                app.to_string_lossy().into(),
            ],
            None,
        )?;
        if signed.status != 0 {
            return Err(Error::msg(format!(
                "failed to sign the OS speech helper: {}",
                signed.stderr.trim()
            )));
        }
    }
    Ok(app)
}

pub const LOCAL_SPEECH_ID: &str = "speech-cohere-nano";
pub const LOCAL_SPEECH_NAME: &str = "Cohere Transcribe 2.0 Nano";
const LOCAL_SPEECH_BASE: &str =
    "https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/main";
const LOCAL_SPEECH_MODEL: (&str, u64) = ("cohere-transcribe-2.0-nano-Q8_0.gguf", 89_564_544);
const LOCAL_SPEECH_PROJECTOR: (&str, u64) =
    ("mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf", 383_457_888);
pub const SPEECH_MODEL_MISSING: &str = "the local speech model is not installed";
const OS_NO_SPEECH: &str = "OS speech-to-text returned no text";
const LOCAL_NO_SPEECH: &str = "local speech-to-text returned no text";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeechPlan {
    pub engine: String,
    pub os_available: bool,
    pub local_installed: bool,
    pub needs_download: bool,
    pub model_name: String,
    pub size_bytes: u64,
}

pub fn speech_locale(language: &str) -> &'static str {
    if language.to_ascii_lowercase().starts_with("pt") {
        "pt-BR"
    } else {
        "en-US"
    }
}

pub fn os_speech_available() -> bool {
    cfg!(any(target_os = "macos", target_os = "windows"))
}

/// The Windows desktop speech recognizers do not include Portuguese.
pub fn os_hears(os_available: bool, windows: bool, language: &str) -> bool {
    os_available && !(windows && speech_locale(language) == "pt-BR")
}

pub const MLX_SPEECH_ID: &str = "speech-mlx-audio";
const MLX_SPEECH_BASE: &str = "https://huggingface.co/mlx-community/cohere-transcribe-2.0-nano-8bit/resolve/a672c2ff33b580749bd81473b4526a1a0b021e9f";
const MLX_SPEECH_FILES: [(&str, u64); 11] = [
    ("alignment_tokenizer/tokenizer.json", 1_639_617),
    ("alignment_tokenizer/tokenizer_config.json", 269),
    ("chat_template.jinja", 1_921),
    ("config.json", 2_422),
    ("generation_config.json", 250),
    ("model.safetensors", 564_756_357),
    ("model.safetensors.index.json", 121_012),
    ("processor_config.json", 1_187),
    ("special_tokens_map.json", 4_086),
    ("tokenizer.json", 1_816_684),
    ("tokenizer_config.json", 4_238),
];

const MLX_SPEECH_SNIPPET: &str = "import os, sys\nout = os.fdopen(os.dup(1), 'w', encoding='utf-8')\nos.dup2(2, 1)\nsys.stdout = sys.stderr\nmodel_path, audio, language = sys.argv[1:4]\nfrom mlx_audio.stt import load\nresult = load(model_path).generate(audio, language=language)\nout.write(result.text)\nout.flush()\n";

fn mlx_dir(paths: &AppPaths) -> PathBuf {
    paths.speech_dir().join("mlx")
}

fn mlx_runner(paths: &AppPaths) -> Option<(PathBuf, PathBuf)> {
    let runners = crate::runners::load_installed(paths).ok()?;
    let runner = crate::runners::installed_runner(&runners, "kokoro").ok()?;
    let python = crate::runners::sibling_python(&runner.binary).ok()?;
    Some((python, runner.install_dir.clone()))
}

fn mlx_installed(paths: &AppPaths) -> bool {
    let dir = mlx_dir(paths);
    MLX_SPEECH_FILES
        .iter()
        .all(|(file, _)| present(&dir.join(file)))
        && mlx_runner(paths).is_some()
}

/// MLX-Audio transcribes on Apple Silicon unless the llama.cpp speech model is already there.
pub fn uses_mlx(paths: &AppPaths, apple_silicon: bool) -> bool {
    apple_silicon && (mlx_installed(paths) || !gguf_installed(paths))
}

pub fn mlx_plan(mut plan: SpeechPlan) -> SpeechPlan {
    plan.size_bytes = MLX_SPEECH_FILES.iter().map(|(_, size)| size).sum();
    plan
}

pub fn download_mlx(paths: &AppPaths, downloader: &dyn crate::fetch::Downloader) -> Result<()> {
    download_files(
        paths,
        downloader,
        &mlx_dir(paths),
        MLX_SPEECH_BASE,
        &MLX_SPEECH_FILES,
    )
}

fn local_dir(paths: &AppPaths) -> PathBuf {
    paths.speech_dir().join("local")
}

fn present(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() > 0)
}

fn local_runner(paths: &AppPaths) -> Option<(PathBuf, PathBuf)> {
    let runners = crate::runners::load_installed(paths).ok()?;
    let runner = crate::runners::installed_runner(&runners, "llama.cpp").ok()?;
    let binary = crate::fetch::find_file(
        &runner.install_dir,
        &["llama-mtmd-cli", "llama-mtmd-cli.exe"],
    )
    .ok()?;
    Some((binary, runner.install_dir.clone()))
}

pub fn local_installed(paths: &AppPaths) -> bool {
    mlx_installed(paths) || gguf_installed(paths)
}

fn gguf_installed(paths: &AppPaths) -> bool {
    let dir = local_dir(paths);
    present(&dir.join(LOCAL_SPEECH_MODEL.0))
        && present(&dir.join(LOCAL_SPEECH_PROJECTOR.0))
        && local_runner(paths).is_some()
}

pub fn plan(paths: &AppPaths, engine: &str, os_available: bool) -> SpeechPlan {
    let use_os = match engine {
        "os" => true,
        "local" => false,
        _ => os_available,
    };
    let installed = local_installed(paths);
    SpeechPlan {
        engine: if use_os { "os" } else { "local" }.into(),
        os_available,
        local_installed: installed,
        needs_download: !use_os && !installed,
        model_name: LOCAL_SPEECH_NAME.into(),
        size_bytes: LOCAL_SPEECH_MODEL.1 + LOCAL_SPEECH_PROJECTOR.1,
    }
}

pub fn download_local(paths: &AppPaths, downloader: &dyn crate::fetch::Downloader) -> Result<()> {
    download_files(
        paths,
        downloader,
        &local_dir(paths),
        LOCAL_SPEECH_BASE,
        &[LOCAL_SPEECH_MODEL, LOCAL_SPEECH_PROJECTOR],
    )
}

fn download_files(
    paths: &AppPaths,
    downloader: &dyn crate::fetch::Downloader,
    dir: &Path,
    base: &str,
    files: &[(&str, u64)],
) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for &(file, size) in files {
        let dest = dir.join(file);
        if present(&dest) {
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let url = format!("{base}/{file}");
        let partial = dir.join(format!("{file}.part"));
        let result = if crate::scheduler::enabled() {
            crate::download::run_file_download(
                paths,
                downloader,
                &format!("{LOCAL_SPEECH_ID}|{file}"),
                LOCAL_SPEECH_NAME,
                &url,
                &partial,
                size,
            )
        } else {
            downloader.download(&url, &partial)
        };
        result?;
        if !present(&partial) {
            return Err(Error::msg(format!(
                "downloaded speech file is empty: {file}"
            )));
        }
        std::fs::rename(&partial, &dest)?;
    }
    Ok(())
}

fn local_template(language: &str) -> String {
    let code = if speech_locale(language) == "pt-BR" {
        "pt"
    } else {
        "en"
    };
    format!(
        "{{%- for message in messages -%}}{{%- if message['role'] == 'user' -%}}{{{{- message['content'] -}}}}{{%- endif -%}}{{%- endfor -%}}{{{{- '<|startofcontext|><|startoftranscript|><|pnc|><|verbatim|><|{code}|>' -}}}}"
    )
}

pub fn local_transcribe(
    paths: &AppPaths,
    processes: &dyn ProcessRunner,
    audio: &Path,
    language: &str,
) -> Result<SpeechResult> {
    if let (true, Some((python, cwd))) = (mlx_installed(paths), mlx_runner(paths)) {
        let code = if speech_locale(language) == "pt-BR" {
            "pt"
        } else {
            "en"
        };
        let ran = processes.run_env(
            &python.to_string_lossy(),
            &[
                "-c".into(),
                MLX_SPEECH_SNIPPET.into(),
                mlx_dir(paths).to_string_lossy().into(),
                audio.to_string_lossy().into(),
                code.into(),
            ],
            Some(&cwd),
            &crate::generate::offline_env(crate::catalog::ModelFormat::Audio),
        )?;
        return heard(ran, audio, MLX_SPEECH_ID);
    }
    if !gguf_installed(paths) {
        return Err(Error::msg(SPEECH_MODEL_MISSING));
    }
    let (binary, cwd) = local_runner(paths).ok_or_else(|| Error::msg(SPEECH_MODEL_MISSING))?;
    let dir = local_dir(paths);
    let args: Vec<String> = vec![
        "--jinja".into(),
        "--chat-template".into(),
        local_template(language),
        "-m".into(),
        dir.join(LOCAL_SPEECH_MODEL.0).to_string_lossy().into(),
        "--mmproj".into(),
        dir.join(LOCAL_SPEECH_PROJECTOR.0).to_string_lossy().into(),
        "--audio".into(),
        audio.to_string_lossy().into(),
        "-p".into(),
        "<__media__>".into(),
        "--no-warmup".into(),
        "-n".into(),
        "512".into(),
        "--temp".into(),
        "0".into(),
        "--offline".into(),
    ];
    let ran = processes.run(&binary.to_string_lossy(), &args, Some(&cwd))?;
    heard(ran, audio, LOCAL_SPEECH_ID)
}

fn heard(ran: crate::runners::ProcessOutput, audio: &Path, engine: &str) -> Result<SpeechResult> {
    if ran.status != 0 {
        let detail = ran.stderr.lines().last().unwrap_or("").trim();
        return Err(Error::msg(format!("local speech-to-text failed: {detail}")));
    }
    let text = ran.stdout.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err(Error::msg(LOCAL_NO_SPEECH));
    }
    Ok(SpeechResult {
        text,
        path: audio.to_path_buf(),
        engine: engine.into(),
        offline: true,
    })
}

/// Uses the OS speech service when there is one and falls back to the local model.
pub fn transcribe_with(
    paths: &AppPaths,
    processes: &dyn ProcessRunner,
    audio: &Path,
    engine: &str,
    language: &str,
    os_available: bool,
) -> Result<SpeechResult> {
    if !audio.is_file() {
        return Err(Error::NotFound(audio.to_path_buf()));
    }
    let os_available = os_hears(os_available, cfg!(windows), language);
    if engine == "local" || (engine == "auto" && !os_available) {
        return local_transcribe(paths, processes, audio, language);
    }
    let os = os_transcribe(paths, processes, audio, language);
    match os {
        Err(error)
            if engine == "auto"
                && error.to_string() != OS_NO_SPEECH
                && error.to_string() != crate::scheduler::STOPPED =>
        {
            if local_installed(paths) {
                local_transcribe(paths, processes, audio, language)
            } else {
                Err(Error::msg(format!("{error}. {SPEECH_MODEL_MISSING}")))
            }
        }
        other => other,
    }
}

/// Transcribes a recording made in the app and removes the temporary file.
pub fn transcribe_recording(
    paths: &AppPaths,
    processes: &dyn ProcessRunner,
    data: &[u8],
    engine: &str,
    language: &str,
) -> Result<SpeechResult> {
    if data.len() < 44 || !data.starts_with(b"RIFF") {
        return Err(Error::msg("the recording is not WAV audio"));
    }
    paths.ensure_layout()?;
    let file = paths.outputs_dir().join("speech-recording.wav");
    std::fs::write(&file, data)?;
    let result = transcribe_with(
        paths,
        processes,
        &file,
        engine,
        language,
        os_speech_available(),
    );
    let _ = std::fs::remove_file(&file);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runners::ProcessOutput;
    use tempfile::tempdir;

    struct SpeechFake {
        fail_compile: bool,
        transcript: String,
    }

    impl ProcessRunner for SpeechFake {
        fn run_env(
            &self,
            program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            _env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            if program == "swiftc" {
                if self.fail_compile {
                    return Ok(ProcessOutput {
                        status: 1,
                        stdout: String::new(),
                        stderr: "swiftc failed".into(),
                    });
                }
                if let Some(index) = args.iter().position(|arg| arg == "-o") {
                    if let Some(path) = args.get(index + 1) {
                        if let Some(parent) = Path::new(path).parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        std::fs::write(path, b"bin")?;
                    }
                }
            }
            if program == "codesign" && self.fail_compile {
                return Ok(ProcessOutput {
                    status: 1,
                    stdout: String::new(),
                    stderr: "codesign failed".into(),
                });
            }
            if program.contains("open") || program.contains("powershell") {
                if let Some(path) = args.last() {
                    if let Some(parent) = Path::new(path).parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(path, &self.transcript)?;
                }
            }
            Ok(ProcessOutput {
                status: 0,
                stdout: String::new(),
                stderr: String::new(),
            })
        }
    }

    #[test]
    fn transcribes_with_the_os_helper() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let audio = dir.path().join("hello.wav");
        std::fs::write(&audio, b"wav").unwrap();
        #[cfg(windows)]
        {
            let result = transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: "Hello from local speech".into(),
                },
                &audio,
            )
            .unwrap();
            assert_eq!(result.text, "Hello from local speech");
            assert_eq!(result.engine, "windows-speech");
            return;
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            assert!(transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: "Hello from local speech".into(),
                },
                &audio,
            )
            .is_err());
            return;
        }
        #[cfg(target_os = "macos")]
        {
            let result = transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: "Hello from local speech".into(),
                },
                &audio,
            )
            .unwrap();
            assert_eq!(result.text, "Hello from local speech");
            assert_eq!(result.engine, "macos-speech");
            assert!(result.offline);
            let again = transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: "Hello again".into(),
                },
                &audio,
            )
            .unwrap();
            assert_eq!(again.text, "Hello again");
        }
    }

    #[test]
    fn speech_reports_permission_and_build_failures() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let audio = dir.path().join("hello.wav");
        std::fs::write(&audio, b"wav").unwrap();
        #[cfg(windows)]
        {
            let result = transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: "speech recognition is not authorized".into(),
                },
                &audio,
            );
            if let Ok(speech) = result {
                assert_eq!(speech.engine, "windows-speech");
            }
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            assert!(transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: "speech recognition is not authorized".into(),
                },
                &audio,
            )
            .unwrap_err()
            .to_string()
            .contains("macOS"));
        }
        #[cfg(target_os = "macos")]
        {
            assert!(transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: "speech recognition is not authorized".into(),
                },
                &audio,
            )
            .unwrap_err()
            .to_string()
            .contains("Speech Recognition permission"));
            assert!(transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: String::new(),
                },
                &audio,
            )
            .is_err());
            assert!(transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: "speech recognizer unavailable".into(),
                },
                &audio,
            )
            .is_err());
            let fresh = tempdir().unwrap();
            let fresh_paths = AppPaths::from_home(fresh.path());
            let fresh_audio = fresh.path().join("hello.wav");
            std::fs::write(&fresh_audio, b"wav").unwrap();
            assert!(transcribe(
                &fresh_paths,
                &SpeechFake {
                    fail_compile: true,
                    transcript: "unused".into(),
                },
                &fresh_audio,
            )
            .is_err());
            assert!(transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: "ok".into(),
                },
                &dir.path().join("missing.wav"),
            )
            .is_err());
        }
        #[cfg(not(target_os = "macos"))]
        {
            assert!(transcribe(
                &paths,
                &SpeechFake {
                    fail_compile: false,
                    transcript: "ok".into(),
                },
                &dir.path().join("missing.wav"),
            )
            .is_err());
        }
    }

    struct LocalFake {
        status: i32,
        stdout: &'static str,
    }

    impl ProcessRunner for LocalFake {
        fn run_env(
            &self,
            _program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            _env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            if let Some(index) = args.iter().position(|arg| arg == "--chat-template") {
                assert!(args[index + 1].ends_with("|>' -}}"));
            }
            Ok(ProcessOutput {
                status: self.status,
                stdout: self.stdout.into(),
                stderr: "boom".into(),
            })
        }
    }

    struct Files(bool);
    impl crate::fetch::Downloader for Files {
        fn download(&self, _url: &str, dest: &Path) -> Result<u64> {
            std::fs::write(
                dest,
                if self.0 {
                    b"GGUF".as_slice()
                } else {
                    b"".as_slice()
                },
            )?;
            Ok(4)
        }
    }

    fn install_local(paths: &AppPaths) {
        let install = paths.runners_dir().join("llama");
        std::fs::create_dir_all(&install).unwrap();
        std::fs::write(install.join("llama-mtmd-cli"), b"bin").unwrap();
        crate::runners::save_installed(
            paths,
            &[crate::runners::InstalledRunner {
                id: "llama.cpp".into(),
                name: "llama.cpp".into(),
                version: "b1".into(),
                formats: vec![crate::catalog::ModelFormat::Gguf],
                binary: install.join("llama-mtmd-cli"),
                install_dir: install,
            }],
        )
        .unwrap();
        download_local(paths, &Files(true)).unwrap();
        download_local(paths, &Files(true)).unwrap();
    }

    #[test]
    fn plans_and_runs_local_speech() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let audio = dir.path().join("a.wav");
        std::fs::write(&audio, b"wav").unwrap();
        let ok = LocalFake {
            status: 0,
            stdout: " hello\n there ",
        };
        assert_eq!(plan(&paths, "auto", true).engine, "os");
        assert_eq!(plan(&paths, "os", false).engine, "os");
        assert!(plan(&paths, "auto", false).needs_download);
        assert!(plan(&paths, "local", true).needs_download);
        assert!(download_local(&paths, &Files(false)).is_err());
        let missing = transcribe_with(&paths, &ok, &audio, "auto", "en-US", false).unwrap_err();
        assert!(missing.to_string().contains(SPEECH_MODEL_MISSING));
        let fallback = transcribe_with(&paths, &ok, &audio, "auto", "en-US", true);
        assert!(fallback
            .unwrap_err()
            .to_string()
            .contains(SPEECH_MODEL_MISSING));
        install_local(&paths);
        assert!(plan(&paths, "local", true).local_installed);
        let result = transcribe_with(&paths, &ok, &audio, "local", "pt-BR", true).unwrap();
        assert_eq!(result.text, "hello there");
        assert_eq!(result.engine, LOCAL_SPEECH_ID);
        assert!(transcribe_with(&paths, &ok, &audio, "auto", "en-US", true).is_ok());
        let _ = transcribe_with(&paths, &ok, &audio, "os", "en-US", true);
        assert!(transcribe_with(&paths, &ok, &dir.path().join("x"), "auto", "en", true).is_err());
        let failed = LocalFake {
            status: 1,
            stdout: "",
        };
        assert!(local_transcribe(&paths, &failed, &audio, "en-US").is_err());
        let empty = LocalFake {
            status: 0,
            stdout: " ",
        };
        assert!(local_transcribe(&paths, &empty, &audio, "en-US").is_err());
        assert!(local_template("pt-BR").contains("<|pt|>"));
        let windows = SpeechFake {
            fail_compile: false,
            transcript: "\u{feff}Hello".into(),
        };
        let heard = transcribe_windows(&paths, &windows, &audio, "pt-BR").unwrap();
        assert_eq!(heard.text, "Hello");
        assert_eq!(heard.engine, "windows-speech");
        assert!(transcribe_windows(&paths, &windows, &audio, "en-US").is_ok());
        assert!(transcribe_windows(&paths, &empty, &audio, "en-US")
            .unwrap_err()
            .to_string()
            .contains("failed"));
        let silence = SpeechFake {
            fail_compile: false,
            transcript: String::new(),
        };
        assert_eq!(
            transcribe_windows(&paths, &silence, &audio, "en-US")
                .unwrap_err()
                .to_string(),
            OS_NO_SPEECH
        );
        if os_speech_available() {
            assert_eq!(
                transcribe_with(&paths, &silence, &audio, "auto", "en-US", true)
                    .unwrap_err()
                    .to_string(),
                OS_NO_SPEECH
            );
        }
        let unavailable = SpeechFake {
            fail_compile: false,
            transcript: "speech recognizer unavailable".into(),
        };
        assert!(transcribe_windows(&paths, &unavailable, &audio, "en-US").is_err());
        assert!(transcribe_recording(&paths, &ok, b"nope", "local", "en-US").is_err());
        let mut wav = b"RIFF".to_vec();
        wav.resize(48, 0);
        assert!(transcribe_recording(&paths, &ok, &wav, "local", "en-US").is_ok());
        assert!(!paths.outputs_dir().join("speech-recording.wav").exists());
    }

    struct AnyFile;
    impl crate::fetch::Downloader for AnyFile {
        fn download(&self, _url: &str, dest: &Path) -> Result<u64> {
            std::fs::write(dest, b"weights")?;
            Ok(7)
        }
    }

    struct MlxHearing(i32, &'static str);
    impl ProcessRunner for MlxHearing {
        fn run_env(
            &self,
            _program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            assert_eq!(args.last().unwrap(), "pt");
            assert!(env.iter().any(|(key, _)| key == "HF_HUB_OFFLINE"));
            Ok(ProcessOutput {
                status: self.0,
                stdout: self.1.into(),
                stderr: "broken".into(),
            })
        }
    }

    #[test]
    fn transcribes_with_mlx_audio() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        assert!(uses_mlx(&paths, true));
        assert!(!uses_mlx(&paths, false));
        download_mlx(&paths, &AnyFile).unwrap();
        download_mlx(&paths, &AnyFile).unwrap();
        assert!(!local_installed(&paths));
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("python"), b"py").unwrap();
        crate::runners::save_installed(
            &paths,
            &[crate::runners::InstalledRunner {
                id: "kokoro".into(),
                name: "MLX-Audio".into(),
                version: "mlx-audio".into(),
                formats: vec![crate::catalog::ModelFormat::Audio],
                install_dir: bin.clone(),
                binary: bin.join("mlx_audio.tts.generate"),
            }],
        )
        .unwrap();
        assert!(local_installed(&paths));
        assert!(mlx_plan(plan(&paths, "local", true)).size_bytes > 500_000_000);
        let audio = dir.path().join("a.wav");
        std::fs::write(&audio, b"wav").unwrap();
        let result = local_transcribe(&paths, &MlxHearing(0, " Olá "), &audio, "pt-BR").unwrap();
        assert_eq!(
            (result.text.as_str(), result.engine.as_str()),
            ("Olá", MLX_SPEECH_ID)
        );
        assert!(local_transcribe(&paths, &MlxHearing(1, ""), &audio, "pt-BR").is_err());
        assert!(!os_hears(true, true, "pt-BR"));
        assert!(os_hears(true, true, "en-US"));
        #[cfg(target_os = "macos")]
        {
            let fake = SpeechFake {
                fail_compile: false,
                transcript: String::new(),
            };
            let app = install_helper(&paths, &fake, b"bundled").unwrap();
            assert_eq!(
                std::fs::read(app.join("Contents/MacOS/transcribe")).unwrap(),
                b"bundled"
            );
        }
    }
}

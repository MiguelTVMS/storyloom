//! Remote model jobs: what travels, and how both ends follow one job.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::channel::{self, Channel, MAX_MESSAGE};
use super::{unavailable, Reply, Request, Service};
use crate::chats::ChatTurn;
use crate::error::{Error, Result};
use crate::hardware::DeviceKind;
use crate::i18n;
use crate::paths::AppPaths;
use crate::safety::PromptLayout;
use crate::settings::Settings;

const HEARTBEAT: Duration = Duration::from_secs(2);
const SILENCE: Duration = Duration::from_secs(20);
const STOP_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    Text,
    Vision,
    Image,
    Audio,
    Embedding,
    Speech,
}

/// The only settings a job carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobSettings {
    pub temperature: f32,
    pub top_p: f32,
    pub top_k: u32,
    pub max_tokens: u32,
    pub context_length: u32,
    pub image_steps: u32,
    pub image_cfg: f32,
    pub image_width: u32,
    pub image_height: u32,
    pub image_seed: i64,
    pub audio_voice: String,
    pub audio_speed: f32,
    pub language: String,
    #[serde(default)]
    pub thinking: bool,
}

impl JobSettings {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            temperature: settings.temperature,
            top_p: settings.top_p,
            top_k: settings.top_k,
            max_tokens: settings.max_tokens,
            context_length: settings.context_length,
            image_steps: settings.image_steps,
            image_cfg: settings.image_cfg,
            image_width: settings.image_width,
            image_height: settings.image_height,
            image_seed: settings.image_seed,
            audio_voice: settings.audio_voice.clone(),
            audio_speed: settings.audio_speed,
            language: settings.language.clone(),
            thinking: matches!(
                settings.thinking,
                crate::thinking::ThinkingChoice::Chosen { enabled: true, .. }
            ),
        }
    }

    /// Applies the asking machine's choices within what the running machine can handle.
    pub fn apply(&self, base: &Settings, context_cap: u32, image_cap: u32) -> Settings {
        let finite = |value: f32, low: f32, high: f32, fallback: f32| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                fallback
            }
        };
        let mut next = base.clone();
        next.temperature = finite(self.temperature, 0.0, 2.0, base.temperature);
        next.top_p = finite(self.top_p, 0.01, 1.0, base.top_p);
        next.top_k = self.top_k.min(1000);
        next.thinking = crate::thinking::ThinkingChoice::Chosen {
            enabled: self.thinking,
            key: None,
        };
        let cap = context_cap.max(512);
        next.context_length = if self.context_length == 0 {
            cap
        } else {
            self.context_length.clamp(512, cap)
        };
        next.max_tokens = self.max_tokens.clamp(1, next.context_length);
        next.autofit_min_context = 0;
        next.image_steps = self.image_steps.clamp(1, 100);
        next.image_cfg = finite(self.image_cfg, 0.0, 30.0, base.image_cfg);
        let side = |value: u32| (value.clamp(64, image_cap.max(64)) / 8) * 8;
        next.image_width = side(self.image_width);
        next.image_height = side(self.image_height);
        next.image_seed = self.image_seed;
        if !self.audio_voice.is_empty()
            && self.audio_voice.len() <= 40
            && self
                .audio_voice
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            next.audio_voice = self.audio_voice.clone();
        }
        next.audio_speed = finite(self.audio_speed, 0.5, 2.0, base.audio_speed);
        next.language = i18n::parse(&self.language).unwrap_or_default().id().into();
        next.speech_language = next.language.clone();
        next
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobFile {
    pub extension: String,
    pub data: String,
}

impl JobFile {
    pub fn read(path: &Path) -> Result<Self> {
        let size = std::fs::metadata(path)?.len();
        if size > 64 * 1024 * 1024 {
            return Err(Error::msg("a job file is too large to send"));
        }
        Ok(Self::from_bytes(
            path.extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("bin"),
            &std::fs::read(path)?,
        ))
    }

    pub fn from_bytes(extension: &str, bytes: &[u8]) -> Self {
        Self {
            extension: extension.into(),
            data: channel::encode(bytes),
        }
    }

    pub fn safe_extension(&self) -> String {
        let extension = self.extension.to_ascii_lowercase();
        if !extension.is_empty()
            && extension.len() <= 5
            && extension.chars().all(|ch| ch.is_ascii_alphanumeric())
        {
            extension
        } else {
            "bin".into()
        }
    }

    pub(crate) fn bytes(&self) -> Result<Vec<u8>> {
        channel::decode(&self.data)
    }

    pub fn write(&self, path: &Path) -> Result<()> {
        std::fs::write(path, channel::decode(&self.data)?)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobRequest {
    pub kind: JobKind,
    pub model_id: String,
    pub prompt: String,
    pub settings: JobSettings,
    #[serde(default)]
    pub turns: Vec<ChatTurn>,
    #[serde(default)]
    pub files: Vec<JobFile>,
    #[serde(default)]
    pub strength: Option<f32>,
    #[serde(default)]
    pub negative: Option<String>,
    #[serde(default)]
    pub persona_reference: bool,
    /// The age written on the asking machine's profile, for the safety checks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_age: Option<String>,
    /// The parts of `prompt`, so the receiving machine's guard reads what was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_layout: Option<PromptLayout>,
    /// The asking machine's edited image prompt templates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_prompts: Option<Box<crate::image_prompts::ImagePrompts>>,
    #[serde(default)]
    pub texts: Vec<String>,
    #[serde(default)]
    pub query: bool,
    /// A helper turn that offers tools to the model.
    #[serde(default)]
    pub tool_chat: Option<crate::tool_chat::ToolChat>,
}

impl JobRequest {
    pub fn new(kind: JobKind, model_id: &str, prompt: &str, settings: &Settings) -> Self {
        Self {
            kind,
            model_id: model_id.into(),
            prompt: prompt.into(),
            settings: JobSettings::from_settings(settings),
            turns: Vec::new(),
            files: Vec::new(),
            strength: None,
            negative: None,
            persona_reference: false,
            profile_age: None,
            guard_layout: None,
            image_prompts: None,
            texts: Vec::new(),
            query: false,
            tool_chat: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobOutput {
    pub text: String,
    pub file: Option<JobFile>,
    pub vectors: Vec<Vec<f32>>,
    pub device: DeviceKind,
    pub runner_id: String,
    pub stopped: bool,
    #[serde(default)]
    pub references_used: usize,
    #[serde(default)]
    pub missing_projector: bool,
    #[serde(default)]
    pub tool_calls: Option<Vec<crate::tool_chat::ToolCall>>,
    /// The model and settings the running machine used for an image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<Box<crate::image_generation::ImageGeneration>>,
}

impl JobOutput {
    pub fn text(text: String, device: DeviceKind, runner_id: String) -> Self {
        Self {
            text,
            file: None,
            vectors: Vec::new(),
            device,
            runner_id,
            stopped: false,
            references_used: 0,
            missing_projector: false,
            tool_calls: None,
            generation: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Queued {
        position: usize,
    },
    Status {
        phase: String,
    },
    Chunk {
        text: String,
    },
    Progress {
        phase: String,
        step: Option<u32>,
        total: Option<u32>,
    },
    Alive,
    Done(Box<JobOutput>),
    Failed {
        message: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
enum Control {
    Stop,
}

pub(crate) fn scratch_root(paths: &AppPaths) -> PathBuf {
    paths.home.join("network-jobs")
}

/// Holds one job's files on the running machine and removes them when the job ends.
pub(crate) struct Scratch {
    paths: AppPaths,
    pub dir: PathBuf,
    outputs: Vec<PathBuf>,
}

impl Scratch {
    pub fn new(paths: &AppPaths, id: u64) -> Result<Self> {
        let dir = scratch_root(paths).join(id.to_string());
        std::fs::create_dir_all(&dir)?;
        Ok(Self {
            paths: paths.clone(),
            dir,
            outputs: Vec::new(),
        })
    }

    pub fn input(&self, index: usize, file: &JobFile) -> Result<PathBuf> {
        let path = self
            .dir
            .join(format!("input-{index}.{}", file.safe_extension()));
        file.write(&path)?;
        Ok(path)
    }

    pub fn take_output(&mut self, path: &Path) -> Result<JobFile> {
        self.outputs.push(path.to_path_buf());
        JobFile::read(path)
    }

    pub fn discard(&mut self, path: PathBuf) {
        self.outputs.push(path);
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
        for path in &self.outputs {
            crate::image_mark::forget(&self.paths, path);
            let _ = crate::image_generation::forget(&self.paths, path);
            let _ = std::fs::remove_file(path);
        }
    }
}

pub(crate) fn execute(
    service: &Arc<Service>,
    channel: Channel,
    peer: &str,
    machine: &str,
    job: JobRequest,
) -> Result<()> {
    let log = crate::logging::Operation::start(
        &service.paths,
        "network",
        "shared_job",
        Some((
            &job.kind,
            &job.model_id,
            &job.prompt,
            &job.negative,
            &job.turns,
            &job.texts,
            &job.tool_chat,
        )),
    );
    let Channel {
        mut reader, writer, ..
    } = channel;
    let runtime = (service.factory)();
    let name = runtime.shared_name(&job);
    let (id, cancel) = service.begin_job(peer, machine, &name, job.kind, true);
    reader.set_timeout(None)?;
    let listening = cancel.clone();
    std::thread::spawn(move || {
        let _ = reader.receive::<Control>(1024);
        listening.store(true, Ordering::SeqCst);
    });
    let finished = Arc::new(AtomicBool::new(false));
    let kind = job.kind;
    let monitor = {
        let writer = writer.clone();
        let cancel = cancel.clone();
        let finished = finished.clone();
        let paths = service.paths.clone();
        let running = Arc::new(AtomicBool::new(false));
        let active = running.clone();
        let handle = std::thread::spawn(move || {
            let mut beat = Instant::now();
            let mut last = crate::image_job::ImageProgress::default();
            let mut woken = false;
            while !finished.load(Ordering::SeqCst) {
                if active.load(Ordering::SeqCst) {
                    if cancel.load(Ordering::SeqCst) {
                        if !woken && kind == JobKind::Text {
                            woken = true;
                            crate::scheduler::stop_waiting();
                        }
                        stop_local(&paths, kind);
                    }
                    if kind == JobKind::Image {
                        let now = crate::image_job::progress(&paths);
                        if now.active && now != last {
                            let _ = writer.send(&Event::Progress {
                                phase: now.phase.clone(),
                                step: now.step,
                                total: now.total,
                            });
                            last = now;
                        }
                    }
                }
                if beat.elapsed() >= HEARTBEAT {
                    beat = Instant::now();
                    if writer.send(&Event::Alive).is_err() {
                        cancel.store(true, Ordering::SeqCst);
                    }
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        (running, handle)
    };
    let (running, monitor) = monitor;
    let mut monitor = Some(monitor);
    let result = service
        .take_turn(&cancel, &mut |position| {
            service.job_state(id, position);
            let _ = writer.send(&Event::Queued { position });
        })
        .and_then(|_turn| {
            service.job_state(id, 0);
            let _ = writer.send(&Event::Status {
                phase: "thinking".into(),
            });
            let mut scratch = Scratch::new(&service.paths, id)?;
            let stop = service.paths.generate_stop_path();
            crate::runners::clear_stop(&stop)?;
            running.store(true, Ordering::SeqCst);
            let send = |event: Event| {
                writer.send(&event).inspect_err(|_| {
                    cancel.store(true, Ordering::SeqCst);
                })
            };
            let output = runtime.run_shared_job(job, &mut scratch, cancel.clone(), &send);
            running.store(false, Ordering::SeqCst);
            finished.store(true, Ordering::SeqCst);
            if let Some(handle) = monitor.take() {
                let _ = handle.join();
            }
            if cancel.load(Ordering::SeqCst) && kind == JobKind::Text {
                let _ = crate::runners::clear_stop(&stop);
            }
            drop(scratch);
            output
        });
    finished.store(true, Ordering::SeqCst);
    if let Some(handle) = monitor.take() {
        let _ = handle.join();
    }
    service.end_job(id, "done");
    log.finish(&result.as_ref().map(|output| {
        (
            &output.text,
            &output.tool_calls,
            output.stopped,
            &output.generation,
        )
    }));
    if !service.alive() {
        return Ok(());
    }
    let event = match result {
        Ok(output) => Event::Done(Box::new(output)),
        Err(error) => Event::Failed {
            message: error.to_string(),
        },
    };
    writer.send(&event)
}

fn stop_local(paths: &AppPaths, kind: JobKind) {
    match kind {
        JobKind::Image => {
            let _ = crate::image_job::stop(paths);
        }
        JobKind::Text => {
            let _ = crate::runners::request_stop(&paths.generate_stop_path());
        }
        JobKind::Vision | JobKind::Audio | JobKind::Embedding | JobKind::Speech => {}
    }
}

pub(crate) fn follow(
    service: &Service,
    id: u64,
    channel: Channel,
    machine: &str,
    job: JobRequest,
    cancel: &dyn Fn() -> bool,
    event: &mut dyn FnMut(Event) -> Result<()>,
) -> Result<JobOutput> {
    let Channel {
        mut reader, writer, ..
    } = channel;
    writer
        .send(&Request::Job(Box::new(job)))
        .map_err(|_| unavailable(machine))?;
    reader.set_timeout(Some(SILENCE))?;
    let (sender, events) = mpsc::channel::<Result<Event>>();
    std::thread::spawn(move || loop {
        let next = reader
            .receive::<serde_json::Value>(MAX_MESSAGE)
            .and_then(|value| {
                if value.get("type").is_some() {
                    return match serde_json::from_value::<Reply>(value)? {
                        Reply::Refused { message } => Ok(Event::Failed { message }),
                        _ => Err(Error::msg("unexpected reply")),
                    };
                }
                Ok(serde_json::from_value::<Event>(value)?)
            });
        let last = !matches!(
            next,
            Ok(Event::Queued { .. }
                | Event::Status { .. }
                | Event::Chunk { .. }
                | Event::Progress { .. }
                | Event::Alive)
        );
        if sender.send(next).is_err() || last {
            break;
        }
    });
    let mut stopping: Option<Instant> = None;
    loop {
        if stopping.is_none() && cancel() {
            stopping = Some(Instant::now());
            let _ = writer.send(&Control::Stop);
        }
        if stopping.is_some_and(|at| at.elapsed() > STOP_WAIT) {
            return Err(Error::msg(crate::scheduler::STOPPED));
        }
        match events.recv_timeout(Duration::from_millis(50)) {
            Ok(Ok(Event::Done(output))) => return Ok(*output),
            Ok(Ok(Event::Failed { message })) => {
                return Err(Error::msg(if stopping.is_some() {
                    crate::scheduler::STOPPED.to_string()
                } else {
                    format!("{machine}: {message}")
                }));
            }
            Ok(Ok(Event::Alive)) => {}
            Ok(Ok(next)) => {
                match &next {
                    Event::Queued { position } => service.job_state(id, *position),
                    Event::Status { phase } if phase == "waiting" => service.job_state(id, 1),
                    Event::Status { .. } => service.job_state(id, 0),
                    _ => {}
                }
                if stopping.is_none() {
                    if let Err(error) = super::routes::watch(&next).and_then(|()| event(next)) {
                        let _ = writer.send(&Control::Stop);
                        return Err(error);
                    }
                }
            }
            Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(if stopping.is_some() {
                    Error::msg(crate::scheduler::STOPPED)
                } else {
                    unavailable(machine)
                });
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

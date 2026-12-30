//! Runs model jobs on another allowed machine, and runs jobs that machine sends here.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use super::guard::Subject;
use super::{runner_for_format, stopped_generation, ImageBatch, Runtime};
use crate::catalog::ModelFormat;
use crate::chats::ChatTurn;
use crate::error::{Error, Result};
use crate::generate::{GenerateRequest, GenerateResult};
use crate::hardware::DeviceKind;
use crate::media::{MediaRequest, MediaResult};
use crate::models::{list_installed_models, model_file, model_present, InstalledModel};
use crate::network::jobs::{Event, JobFile, Scratch};
use crate::network::{self, JobKind, JobOutput, JobRequest, SharedModel};
use crate::references::{ReferencePhoto, ReferenceReport};
use crate::runners::{CancelCheck, ProcessOutput, ProcessRunner};
use crate::settings::Settings;
use crate::speech::SpeechResult;

pub(crate) const SPEECH_JOB: &str = "speech";

/// Whether this computer can turn speech into text for another computer.
pub(crate) fn speech_ready(paths: &crate::paths::AppPaths) -> bool {
    let settings = Settings::load(paths).unwrap_or_default();
    let os = crate::speech::os_hears(
        crate::speech::os_speech_available(),
        cfg!(windows),
        crate::settings::speech_language(&settings),
    );
    let plan = crate::speech::plan(paths, &settings.speech_engine, os);
    match plan.engine.as_str() {
        "os" => plan.os_available,
        _ => plan.local_installed,
    }
}

/// The models this computer uses by default for each kind of work.
pub(crate) fn preferred_models(paths: &crate::paths::AppPaths) -> Vec<String> {
    preferences(paths).into_iter().map(|(_, id)| id).collect()
}

fn preferences(paths: &crate::paths::AppPaths) -> Vec<(JobKind, String)> {
    let Ok(settings) = Settings::load(paths) else {
        return Vec::new();
    };
    let resolve = |setup: &str, model: &str| {
        crate::setups::setup_by_id(paths, setup.trim())
            .map(|setup| setup.model_id)
            .unwrap_or_else(|_| model.to_string())
    };
    [
        (
            JobKind::Text,
            resolve(
                &settings.conversation_setup_id,
                &settings.conversation_model_id,
            ),
        ),
        (
            JobKind::Image,
            resolve(
                &settings.image_generation_setup_id,
                &settings.image_generation_model_id,
            ),
        ),
        (
            JobKind::Vision,
            resolve(
                &settings.image_recognition_setup_id,
                &settings.image_recognition_model_id,
            ),
        ),
        (JobKind::Embedding, settings.embedding_model_id.clone()),
        (JobKind::Audio, settings.audio_model_id.clone()),
    ]
    .into_iter()
    .filter(|(_, id)| {
        !id.trim().is_empty() && !network::is_remote(id) && !crate::providers::is_external(id)
    })
    .collect()
}

struct Flag(Arc<AtomicBool>);

impl CancelCheck for Flag {
    fn cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Lets a remote Stop end a runner that normally runs to completion.
struct Stoppable<'a> {
    inner: &'a dyn ProcessRunner,
    cancel: Flag,
}

impl ProcessRunner for Stoppable<'_> {
    fn run_env(
        &self,
        program: &str,
        args: &[String],
        cwd: Option<&PathBuf>,
        env: &[(String, String)],
    ) -> Result<ProcessOutput> {
        let ran = self
            .inner
            .run_stream_env(program, args, cwd, env, &self.cancel, &mut |_| Ok(()))?;
        if ran.stopped {
            return Err(Error::msg(crate::scheduler::STOPPED));
        }
        Ok(ran.output)
    }
}

fn job_settings(settings: &Settings) -> Settings {
    let mut settings = settings.clone();
    settings.language = crate::settings::speech_language(&settings).into();
    settings
}

fn stopped(error: &Error) -> bool {
    error.to_string() == crate::scheduler::STOPPED
}

fn output_path(runtime: &Runtime, kind: &str, file: &JobFile) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_micros())
        .unwrap_or(0);
    runtime
        .paths
        .outputs_dir()
        .join(format!("{kind}-{stamp}.{}", file.safe_extension()))
}

fn output_files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default()
}

/// The details the running computer sent, or what is known here when an older version sent none.
fn remote_generation(
    shared: Option<&InstalledModel>,
    model: &str,
    output: &JobOutput,
    settings: &Settings,
    request: &MediaRequest,
    references: usize,
    path: &Path,
) -> crate::image_generation::ImageGeneration {
    let machine = shared
        .map(|found| found.path.to_string_lossy().into_owned())
        .unwrap_or_default();
    let embedded = crate::image_generation::embedded(path).map(|(found, _)| found);
    let mut generation = match &output.generation {
        Some(sent) => sent.as_ref().clone().bounded(),
        None => {
            let mut known = embedded.clone().unwrap_or_default();
            let mut asked = crate::image_generation::ImageGeneration::default();
            asked.requested(settings, request.negative.as_deref());
            if references > 0 {
                asked.set("reference_images", references.to_string());
            } else if let Some(strength) = request.strength.filter(|_| request.image_path.is_some())
            {
                asked.set("strength", format!("{strength:.2}"));
            }
            known.merge_embedded(&asked);
            known.model_id = model.into();
            known.model_name = shared
                .map(|found| {
                    found
                        .name
                        .strip_suffix(&format!(" ({machine})"))
                        .unwrap_or(&found.name)
                        .to_string()
                })
                .unwrap_or_default();
            known.runner = output.runner_id.clone();
            known.device = crate::image_generation::device_name(output.device).into();
            crate::image_generation::app_choices(
                &mut known,
                &request.prompt,
                &settings.image_prompts,
                true,
            );
            known
        }
    };
    if let Some(found) = &embedded {
        generation.merge_embedded(found);
    }
    if generation.model_name.is_empty() {
        generation.model_name = model.into();
    }
    generation.remote = true;
    generation.machine = machine;
    generation
}

impl Runtime {
    /// A local model or a model on an allowed machine.
    pub fn usable_model(&self, id: &str) -> Result<InstalledModel> {
        if crate::providers::is_external(id) {
            crate::providers::model(&self.paths, id)
        } else if network::is_remote(id) {
            network::remote_model(&self.paths, id)
        } else {
            model_file(&self.paths, id)
        }
    }

    /// True when a remote model id should run directly on its own computer.
    pub(super) fn runs_directly(&self, kind: JobKind, id: Option<&str>) -> bool {
        id.is_some_and(|id| {
            network::is_remote(id) && !network::routes::follows(&self.paths, kind, id)
        })
    }

    /// Swaps a chosen remote model that could not take the work for a model on this computer.
    pub(super) fn here_instead(&self, kind: JobKind, id: &str) -> Result<String> {
        if !network::is_remote(id) {
            return Ok(id.to_string());
        }
        network::routes::fallback_model(&self.paths, kind, id)
            .ok_or_else(|| network::remote_unavailable(&self.paths, id))
    }

    pub(super) fn request_here(
        &self,
        kind: JobKind,
        mut request: GenerateRequest,
    ) -> Result<GenerateRequest> {
        if let Some(id) = request
            .model_id
            .as_deref()
            .filter(|id| network::is_remote(id))
        {
            request.model_id = Some(self.here_instead(kind, id)?);
        }
        Ok(request)
    }

    /// Sends a text or image recognition job to the computer chosen for that work.
    pub(super) fn routed_text(
        &self,
        kind: JobKind,
        request: &GenerateRequest,
        settings: &Settings,
        turns: &[ChatTurn],
        on_chunk: &mut dyn FnMut(&str) -> Result<()>,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Option<Result<GenerateResult>> {
        network::routes::run(&self.paths, kind, request.model_id.as_deref(), |id| {
            let request = GenerateRequest {
                model_id: Some(id.into()),
                ..request.clone()
            };
            self.remote_text(request, settings, turns, on_chunk, on_status)
        })
    }

    pub(super) fn routed_tools(
        &self,
        request: &GenerateRequest,
        settings: &Settings,
        chat: &crate::tool_chat::ToolChat,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Option<Result<crate::tool_chat::ToolReply>> {
        network::routes::run(
            &self.paths,
            JobKind::Text,
            request.model_id.as_deref(),
            |id| {
                let request = GenerateRequest {
                    model_id: Some(id.into()),
                    ..request.clone()
                };
                self.remote_tools(request, settings, chat, on_status)
            },
        )
    }

    /// Makes the images it can on the chosen computer and hands back the ones finished there
    /// when this computer has to make the rest.
    pub(super) fn routed_images(
        &self,
        wanted: &str,
        request: &MediaRequest,
        subject: Subject<'_>,
        count: u32,
        finished: &mut dyn FnMut(&MediaResult) -> Result<()>,
    ) -> Result<(ImageBatch, bool)> {
        let mut batch = ImageBatch::new(ReferenceReport::default());
        for index in 1..=count {
            let made = network::routes::run(&self.paths, JobKind::Image, Some(wanted), |id| {
                crate::image_job::set_count(&self.paths, index, count);
                crate::image_job::check_stopped(&self.paths)?;
                self.remote_image(id, request, subject, i64::from(index - 1))
            });
            let Some(made) = made else {
                return Ok((batch, false));
            };
            let (image, report) = made?;
            finished(&image)?;
            batch.report = report;
            batch.images.push(image);
        }
        Ok((batch, true))
    }

    pub(super) fn routed_audio(&self, wanted: &str, prompt: &str) -> Option<Result<MediaResult>> {
        network::routes::run(&self.paths, JobKind::Audio, Some(wanted), |id| {
            self.remote_audio(id, prompt)
        })
    }

    pub(super) fn routed_speech(
        &self,
        file: &dyn Fn() -> Result<JobFile>,
        path: &Path,
    ) -> Option<Result<SpeechResult>> {
        network::routes::run(&self.paths, JobKind::Speech, None, |id| {
            let machine = network::split_remote(id)
                .map(|(machine, _)| machine)
                .unwrap_or("");
            self.remote_speech(machine, file()?, path)
        })
    }

    pub(super) fn text_cancel(&self) -> impl Fn() -> bool {
        let stop = self.paths.generate_stop_path();
        let background = crate::scheduler::enabled() && crate::scheduler::is_background();
        let token = crate::scheduler::stop_token();
        let paths = self.paths.clone();
        let image = crate::image_job::in_session(&paths);
        if !background {
            let _ = crate::runners::clear_stop(&stop);
        }
        move || {
            if background {
                crate::scheduler::shutting_down()
            } else {
                stop.exists()
                    || (crate::scheduler::enabled() && crate::scheduler::stopped_since(token))
                    || (image && crate::image_job::check_stopped(&paths).is_err())
            }
        }
    }

    pub(crate) fn remote_text(
        &self,
        request: GenerateRequest,
        settings: &Settings,
        turns: &[ChatTurn],
        on_chunk: &mut dyn FnMut(&str) -> Result<()>,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<GenerateResult> {
        self.remote_generation(request, settings, turns, None, on_chunk, on_status)
            .map(|(result, _)| result)
    }

    pub(super) fn remote_tools(
        &self,
        request: GenerateRequest,
        settings: &Settings,
        chat: &crate::tool_chat::ToolChat,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<crate::tool_chat::ToolReply> {
        let (result, calls) = self.remote_generation(
            request,
            settings,
            &[],
            Some(chat),
            &mut |_| Ok(()),
            on_status,
        )?;
        Ok(match calls {
            _ if result.stopped => crate::tool_chat::ToolReply::default(),
            Some(calls) => crate::tool_chat::ToolReply {
                content: result.text,
                calls,
            },
            None => crate::tool_chat::from_text(&result.text),
        })
    }

    fn remote_generation(
        &self,
        request: GenerateRequest,
        settings: &Settings,
        turns: &[ChatTurn],
        tools: Option<&crate::tool_chat::ToolChat>,
        on_chunk: &mut dyn FnMut(&str) -> Result<()>,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<(GenerateResult, Option<Vec<crate::tool_chat::ToolCall>>)> {
        let id = request.model_id.clone().unwrap_or_default();
        let (machine, model) =
            network::split_remote(&id).ok_or_else(|| Error::msg("not a remote model"))?;
        if request.prompt.trim().is_empty() {
            return Err(Error::msg("prompt is empty"));
        }
        let mut settings = job_settings(&self.adapted_settings(settings.clone(), &id));
        settings.thinking = crate::thinking::ThinkingChoice::Chosen {
            enabled: crate::thinking::saved(&self.paths, &id),
            key: network::remote_thinking(&self.paths, &id),
        };
        let mut job = JobRequest::new(JobKind::Text, model, &request.prompt, &settings);
        job.turns = turns.to_vec();
        if let Some(chat) = tools {
            job.tool_chat = Some(chat.clone());
            let settings = &mut job.settings;
            settings.context_length = settings
                .context_length
                .max(crate::tool_chat::HELPER_CONTEXT);
            settings.max_tokens = settings.max_tokens.max(crate::tool_chat::HELPER_TOKENS);
        }
        if let Some(image) = request.image_path.as_deref() {
            job.kind = JobKind::Vision;
            job.files.push(JobFile::read(Path::new(image))?);
        }
        let cancel = self.text_cancel();
        let image = crate::image_job::in_session(&self.paths);
        let result = network::run_job(
            &self.paths,
            machine,
            job,
            &cancel,
            &mut |event| match event {
                Event::Chunk { text } => on_chunk(&text),
                Event::Queued { .. } => {
                    if image {
                        crate::image_job::set_waiting(&self.paths, Some("waiting"));
                    }
                    on_status("waiting")
                }
                Event::Status { phase } => {
                    if image {
                        crate::image_job::set_waiting(&self.paths, None);
                    }
                    on_status(&phase)
                }
                _ => Ok(()),
            },
        );
        let _ = on_status("");
        if !crate::scheduler::is_background() {
            let _ = crate::runners::clear_stop(&self.paths.generate_stop_path());
        }
        match result {
            Ok(output) => Ok((
                GenerateResult {
                    text: output.text,
                    device: output.device,
                    runner_id: output.runner_id,
                    model_id: id,
                    offline: true,
                    stopped: output.stopped,
                },
                output.tool_calls,
            )),
            Err(error) if stopped(&error) => {
                Ok((stopped_generation("remote", &id, DeviceKind::Cpu), None))
            }
            Err(error) => Err(error),
        }
    }

    pub(super) fn remote_images(
        &self,
        id: &str,
        request: &MediaRequest,
        subject: Subject<'_>,
        count: u32,
        finished: &mut dyn FnMut(&MediaResult) -> Result<()>,
    ) -> Result<ImageBatch> {
        let mut batch = ImageBatch::new(ReferenceReport::default());
        for index in 1..=count {
            crate::image_job::set_count(&self.paths, index, count);
            crate::image_job::check_stopped(&self.paths)?;
            let (image, report) = self.remote_image(id, request, subject, i64::from(index - 1))?;
            finished(&image)?;
            batch.report = report;
            batch.images.push(image);
        }
        Ok(batch)
    }

    fn remote_image(
        &self,
        id: &str,
        request: &MediaRequest,
        subject: Subject<'_>,
        offset: i64,
    ) -> Result<(MediaResult, ReferenceReport)> {
        let (machine, model) =
            network::split_remote(id).ok_or_else(|| Error::msg("not a remote model"))?;
        let current = self.settings()?;
        let mut settings = job_settings(&current);
        settings.language = crate::safety::ui_language(&current);
        if settings.image_seed >= 0 {
            settings.image_seed = settings.image_seed.wrapping_add(offset);
        }
        let mut job = JobRequest::new(JobKind::Image, model, &request.prompt, &settings);
        job.strength = request.strength;
        job.negative = request.negative.clone();
        job.persona_reference = request.persona_reference;
        job.guard_layout = subject.layout.cloned();
        let prompts = &current.image_prompts;
        if prompts.edited() {
            if offset == 0 {
                if request.persona_reference {
                    let count = request.references.len().clamp(1, 8);
                    for tagged in [true, false] {
                        let scene = crate::references::referenced_scene(
                            &request.prompt,
                            count,
                            tagged,
                            prompts,
                        );
                        self.check_final_image_prompt(&current, request, &scene, subject.age)?;
                    }
                } else {
                    self.check_final_image_prompt(&current, request, &request.prompt, subject.age)?;
                }
            }
            job.image_prompts = Some(Box::new(prompts.clone()));
        }
        job.profile_age = subject.age.map(|age| age.trim().to_string());
        let mut photos = request.references.clone();
        let base = request
            .image_path
            .as_deref()
            .map(str::trim)
            .filter(|path| !path.is_empty());
        if photos.is_empty() {
            if let Some(path) = base {
                photos.push(ReferencePhoto {
                    profile_id: String::new(),
                    id: String::new(),
                    path: path.into(),
                    label: String::new(),
                });
            }
        }
        for photo in photos.iter().take(8) {
            job.files.push(JobFile::read(Path::new(&photo.path))?);
        }
        let cancel = || crate::image_job::check_stopped(&self.paths).is_err();
        let result = network::run_job(&self.paths, machine, job, &cancel, &mut |event| {
            match event {
                Event::Queued { .. } => crate::image_job::set_waiting(&self.paths, Some("waiting")),
                Event::Status { .. } => crate::image_job::set_waiting(&self.paths, None),
                Event::Progress { phase, step, total } => {
                    crate::image_job::set_progress(&self.paths, &phase, step, total)
                }
                _ => {}
            }
            Ok(())
        });
        crate::image_job::check_stopped(&self.paths)?;
        let output = result.map_err(|error| {
            if stopped(&error) {
                Error::msg(crate::image_job::IMAGE_STOPPED)
            } else {
                error
            }
        })?;
        let derived = crate::safety::request_real_photo(&self.paths, request);
        let media = self.store_media(id, &request.prompt, Some(derived), &output)?;
        let report = ReferenceReport {
            used: photos
                .iter()
                .take(output.references_used)
                .cloned()
                .collect(),
            total: photos.len(),
            missing_projector: output.missing_projector,
        };
        crate::references::save_for_request(&self.paths, &media.path, &photos, &report)?;
        let generation = remote_generation(
            network::remote_model(&self.paths, id).ok().as_ref(),
            model,
            &output,
            &settings,
            request,
            report.used.len(),
            &media.path,
        );
        crate::image_generation::save(&self.paths, &media.path, &generation)?;
        Ok((media, report))
    }

    pub(super) fn remote_audio(&self, id: &str, prompt: &str) -> Result<MediaResult> {
        let (machine, model) =
            network::split_remote(id).ok_or_else(|| Error::msg("not a remote model"))?;
        let settings = job_settings(&self.settings()?);
        let job = JobRequest::new(JobKind::Audio, model, prompt, &settings);
        let cancel = self.text_cancel();
        let output = network::run_job(&self.paths, machine, job, &cancel, &mut |_| Ok(()))?;
        self.store_media(id, prompt, None, &output)
    }

    fn store_media(
        &self,
        id: &str,
        prompt: &str,
        image_source: Option<bool>,
        output: &JobOutput,
    ) -> Result<MediaResult> {
        let file = output
            .file
            .as_ref()
            .ok_or_else(|| Error::msg("the other machine sent no file"))?;
        let kind = if image_source.is_some() {
            "image"
        } else {
            "audio"
        };
        let path = output_path(self, kind, file);
        if let Some(derived) = image_source {
            self.safety
                .publish_image(&self.paths, &path, &file.bytes()?, derived)?;
        } else {
            file.write(&path)?;
        }
        Ok(MediaResult {
            path,
            prompt: prompt.into(),
            kind: kind.into(),
            device: output.device,
            runner_id: output.runner_id.clone(),
            model_id: id.into(),
            offline: true,
        })
    }

    pub(super) fn remote_speech(
        &self,
        machine: &str,
        file: JobFile,
        path: &Path,
    ) -> Result<SpeechResult> {
        let settings = job_settings(&self.settings()?);
        let mut job = JobRequest::new(JobKind::Speech, SPEECH_JOB, "", &settings);
        job.files.push(file);
        let cancel = self.text_cancel();
        let output = network::run_job(&self.paths, machine, job, &cancel, &mut |_| Ok(()))?;
        Ok(SpeechResult {
            text: output.text,
            path: path.to_path_buf(),
            engine: output.runner_id,
            offline: true,
        })
    }

    pub(super) fn context_cap(&self, model: &InstalledModel, ram: u64) -> u32 {
        let (_, automatic) = crate::settings::adaptive_limits(ram, model.size_bytes);
        let limit = self.model_context_limit(&model.id).ok();
        let automatic = limit
            .as_ref()
            .and_then(|limit| limit.recommended_context)
            .unwrap_or(automatic);
        let cap = automatic.saturating_mul(4);
        limit
            .and_then(|limit| limit.context_limit)
            .map_or(cap, |limit| cap.min(limit))
    }

    /// Models this machine can run for an allowed machine.
    pub(crate) fn shared_models(&self) -> Result<Vec<SharedModel>> {
        let hardware = self.hardware();
        let settings = self.settings()?;
        let runners = crate::runners::load_installed(&self.paths)?;
        let mut shared = Vec::new();
        let preferred = preferences(&self.paths);
        for model in list_installed_models(&self.paths)? {
            if !model_present(&model) {
                continue;
            }
            let mock = crate::mock::is_mock_model(&model.id);
            let usable = if mock {
                true
            } else if crate::embed_runtime::usable_embedding(&model) {
                true
            } else {
                model.format != ModelFormat::Embedding
                    && crate::catalog::format_supported(&hardware, model.format)
                    && runner_for_format(&runners, &model, &settings).is_ok()
                    && crate::context_limit::reject_companion_gguf(&model.path).is_ok()
            };
            if !usable {
                continue;
            }
            let limit = if model.format.is_text() {
                self.model_context_limit(&model.id).ok()
            } else {
                None
            };
            shared.push(SharedModel {
                preferred: preferred
                    .iter()
                    .filter(|(_, id)| *id == model.id)
                    .map(|(kind, _)| *kind)
                    .collect(),
                thinking: crate::thinking::model_key(&model),
                sees_images: crate::model_runtime::sees_images(&model),
                context_limit: limit.as_ref().and_then(|limit| limit.context_limit),
                recommended_context: limit.and_then(|limit| limit.recommended_context),
                id: model.id,
                name: model.name,
                format: model.format,
                size_bytes: model.size_bytes,
            });
        }
        Ok(shared)
    }

    pub(crate) fn shared_name(&self, job: &JobRequest) -> String {
        model_file(&self.paths, &job.model_id)
            .map(|model| model.name)
            .unwrap_or_else(|_| job.model_id.clone())
    }

    pub(crate) fn run_shared_job(
        &self,
        job: JobRequest,
        scratch: &mut Scratch,
        cancel: Arc<AtomicBool>,
        send: &dyn Fn(Event) -> Result<()>,
    ) -> Result<JobOutput> {
        let _here = network::routes::Scope::here();
        let _foreground = crate::scheduler::ForegroundScope::enter();
        let base = self.settings()?;
        let hardware = self.hardware();
        let processes = Stoppable {
            inner: self.processes.as_ref(),
            cancel: Flag(cancel.clone()),
        };
        let mut files = Vec::new();
        for (index, file) in job.files.iter().take(8).enumerate() {
            files.push(scratch.input(index, file)?);
        }
        if job.kind == JobKind::Speech {
            let audio = files
                .first()
                .ok_or_else(|| Error::msg("the speech job has no audio"))?;
            let settings = job.settings.apply(&base, 2048, 512);
            self.paths.ensure_layout()?;
            scratch.discard(self.paths.outputs_dir().join("speech-result.txt"));
            let heard = crate::speech::transcribe_with(
                &self.paths,
                &processes,
                audio,
                &base.speech_engine,
                &settings.language,
                crate::speech::os_speech_available(),
            )?;
            return Ok(JobOutput::text(heard.text, DeviceKind::Cpu, heard.engine));
        }
        if network::is_remote(&job.model_id) {
            return Err(Error::msg("a machine runs only its own models"));
        }
        let model = model_file(&self.paths, &job.model_id)?;
        let image_cap = if hardware.ram_bytes >= 32 << 30 {
            2048
        } else {
            1024
        };
        let mut settings = job.settings.apply(
            &base,
            self.context_cap(&model, hardware.ram_bytes),
            image_cap,
        );
        let request = GenerateRequest {
            prompt: job.prompt.clone(),
            model_id: Some(model.id.clone()),
            image_path: None,
        };
        let text_output = |result: GenerateResult| JobOutput {
            stopped: result.stopped,
            ..JobOutput::text(result.text, result.device, result.runner_id)
        };
        match job.kind {
            JobKind::Text => {
                settings.adapt = false;
                let chunk = |text: &str| send(Event::Chunk { text: text.into() });
                let status = |phase: &str| {
                    send(Event::Status {
                        phase: phase.into(),
                    })
                };
                if let Some(mut chat) = job.tool_chat.clone() {
                    let (runner, _, _, device) =
                        self.generation_target_with(&request, settings.clone())?;
                    let reply = self.generate_tools(
                        &model.id,
                        settings,
                        &job.prompt,
                        &mut chat,
                        &mut |phase| status(phase),
                    )?;
                    return Ok(JobOutput {
                        stopped: cancel.load(Ordering::SeqCst),
                        tool_calls: Some(reply.calls),
                        ..JobOutput::text(reply.content, device, runner.id)
                    });
                }
                let result = if job.turns.is_empty() {
                    self.generate_stream_status(request, settings, chunk, status)?
                } else {
                    self.generate_chat_status(request, settings, &job.turns, chunk, status)?
                };
                Ok(text_output(result))
            }
            JobKind::Vision => {
                let image = files
                    .first()
                    .ok_or_else(|| Error::msg("image path is missing"))?;
                settings.adapt = false;
                let (runner, model, settings, device) =
                    self.generation_target_with(&request, settings)?;
                let _permit = self.schedule_other(&model, &settings)?;
                Ok(text_output(self.read_image(
                    &runner,
                    &model,
                    &processes,
                    &job.prompt,
                    image,
                    &settings,
                    device,
                    &processes.cancel,
                )?))
            }
            JobKind::Image => {
                if model.format != ModelFormat::Image {
                    return Err(Error::msg("image generation needs an image model"));
                }
                settings.adapt = true;
                settings.language = job.settings.language.chars().take(40).collect();
                settings.image_prompts = job.image_prompts.as_deref().cloned().unwrap_or_default();
                settings.image_prompts.validate()?;
                let references: Vec<ReferencePhoto> = files
                    .iter()
                    .map(|path| ReferencePhoto {
                        profile_id: String::new(),
                        id: String::new(),
                        path: path.to_string_lossy().into(),
                        label: String::new(),
                    })
                    .collect();
                let media = MediaRequest {
                    prompt: job.prompt.clone(),
                    model_id: Some(model.id.clone()),
                    image_path: references.first().map(|photo| photo.path.clone()),
                    strength: job.strength.map(|value| value.clamp(0.0, 1.0)),
                    negative: job.negative.clone(),
                    persona_reference: job.persona_reference,
                    references: if job.persona_reference {
                        references
                    } else {
                        Vec::new()
                    },
                };
                let (image, report) = self.generate_image_with_settings(
                    media,
                    Some(settings),
                    Subject {
                        age: job.profile_age.as_deref(),
                        layout: job.guard_layout.as_ref(),
                    },
                )?;
                let file = scratch.take_output(&image.path)?;
                let generation =
                    crate::image_generation::find(&self.paths, &image.path)?.map(Box::new);
                Ok(JobOutput {
                    file: Some(file),
                    generation,
                    references_used: report.used.len(),
                    missing_projector: report.missing_projector,
                    ..JobOutput::text(String::new(), image.device, image.runner_id)
                })
            }
            JobKind::Audio => {
                if model.format != ModelFormat::Audio {
                    return Err(Error::msg("audio generation needs an audio model"));
                }
                let (runner, model, settings, device) =
                    self.generation_target_with(&request, settings)?;
                let _permit = self.schedule_other(&model, &settings)?;
                let before = output_files(&self.paths.outputs_dir());
                let audio = if crate::mock::is_mock_model(&model.id) {
                    crate::mock::generate_audio(&self.paths, &job.prompt, device)
                } else {
                    crate::media::generate_audio(
                        &self.paths,
                        &runner,
                        &model,
                        &processes,
                        &job.prompt,
                        &settings,
                        device,
                    )
                };
                for path in output_files(&self.paths.outputs_dir()) {
                    let audio_file = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.starts_with("audio-"));
                    if audio_file && !before.contains(&path) {
                        scratch.discard(path);
                    }
                }
                let audio = audio?;
                let file = scratch.take_output(&audio.path)?;
                Ok(JobOutput {
                    file: Some(file),
                    ..JobOutput::text(String::new(), audio.device, audio.runner_id)
                })
            }
            JobKind::Embedding => {
                let embedder = crate::embed_runtime::embedder_for_model(&self.paths, model)?;
                let vectors = if job.query {
                    let mut vectors = Vec::new();
                    for text in &job.texts {
                        if cancel.load(Ordering::SeqCst) {
                            return Err(Error::msg(crate::scheduler::STOPPED));
                        }
                        vectors.push(embedder.embed_query(text)?);
                    }
                    vectors
                } else {
                    let mut vectors = Vec::new();
                    for batch in job.texts.chunks(16) {
                        if cancel.load(Ordering::SeqCst) {
                            return Err(Error::msg(crate::scheduler::STOPPED));
                        }
                        vectors.extend(embedder.embed_passages(batch)?);
                    }
                    vectors
                };
                Ok(JobOutput {
                    vectors,
                    ..JobOutput::text(String::new(), DeviceKind::Cpu, "embedding".into())
                })
            }
            JobKind::Speech => Err(Error::msg("the speech job has no audio")),
        }
    }
}

/// Computes embeddings on an allowed machine. The vectors are stored here.
pub(crate) struct RemoteEmbedder {
    pub paths: crate::paths::AppPaths,
    pub id: String,
}

impl RemoteEmbedder {
    fn run(&self, texts: &[String], query: bool) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let (machine, model) =
            network::split_remote(&self.id).ok_or_else(|| Error::msg("not a remote model"))?;
        let settings = Settings::load(&self.paths)?;
        let mut job = JobRequest::new(JobKind::Embedding, model, "", &settings);
        job.texts = texts.to_vec();
        job.query = query;
        let vectors = network::run_job(
            &self.paths,
            machine,
            job,
            &crate::scheduler::shutting_down,
            &mut |_| Ok(()),
        )?
        .vectors;
        if vectors.len() != texts.len() {
            return Err(Error::msg("embedding model returned no vector"));
        }
        Ok(vectors)
    }
}

impl crate::embed::Embedder for RemoteEmbedder {
    fn model_id(&self) -> &str {
        &self.id
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        self.embed_passage(text)
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        Ok(self.run(&[text.into()], true)?.remove(0))
    }

    fn embed_passage(&self, text: &str) -> Result<Vec<f32>> {
        Ok(self.run(&[text.into()], false)?.remove(0))
    }

    fn embed_passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        self.run(texts, false)
    }
}

/// Embeds on the computer chosen for embeddings and stays on this computer once that one cannot.
pub(crate) struct RoutedEmbedder {
    remote: RemoteEmbedder,
    local: Option<Box<dyn crate::embed::Embedder>>,
    /// The id vectors from the other computer are stored under.
    shared_id: String,
    here: std::cell::Cell<bool>,
}

impl RoutedEmbedder {
    pub(crate) fn new(
        remote: RemoteEmbedder,
        local: Option<Box<dyn crate::embed::Embedder>>,
    ) -> Self {
        let owner = network::routes::owner_id(&remote.id);
        let shared_id = match &local {
            Some(local) if local.model_id() == owner => owner.to_string(),
            _ => remote.id.clone(),
        };
        Self {
            remote,
            local,
            shared_id,
            here: std::cell::Cell::new(false),
        }
    }

    fn attempt<T>(&self, run: impl Fn(&dyn crate::embed::Embedder) -> Result<T>) -> Result<T> {
        if !self.here.get() {
            let chosen = Some(self.remote.id.as_str());
            match network::routes::run(&self.remote.paths, JobKind::Embedding, chosen, |_| {
                run(&self.remote)
            }) {
                Some(result) => return result,
                None => self.here.set(true),
            }
        }
        match &self.local {
            Some(local) => run(local.as_ref()),
            None => Err(network::remote_unavailable(
                &self.remote.paths,
                &self.remote.id,
            )),
        }
    }
}

impl crate::embed::Embedder for RoutedEmbedder {
    fn model_id(&self) -> &str {
        match &self.local {
            Some(local) if self.here.get() => local.model_id(),
            _ => &self.shared_id,
        }
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        self.attempt(|embedder| embedder.embed_passage(text))
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        self.attempt(|embedder| embedder.embed_query(text))
    }

    fn embed_passage(&self, text: &str) -> Result<Vec<f32>> {
        self.attempt(|embedder| embedder.embed_passage(text))
    }

    fn embed_passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        self.attempt(|embedder| embedder.embed_passages(texts))
    }
}

#[cfg(test)]
mod generation_tests {
    use super::*;

    #[test]
    fn keeps_what_is_known_when_an_older_computer_sends_no_details() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing.png");
        let output = JobOutput::text(String::new(), DeviceKind::Gpu, "sd.cpp".into());
        let shared = InstalledModel {
            id: "remote".into(),
            name: "Painter (Beta)".into(),
            format: ModelFormat::Image,
            path: "Beta".into(),
            size_bytes: 1,
        };
        let mut request = MediaRequest {
            prompt: "Art style: ink\na harbor".into(),
            model_id: None,
            image_path: Some("start.png".into()),
            strength: Some(0.5),
            negative: Some("blur".into()),
            persona_reference: false,
            references: Vec::new(),
        };
        let settings = Settings::default();
        let found = remote_generation(
            Some(&shared),
            "painter",
            &output,
            &settings,
            &request,
            0,
            &path,
        );
        assert_eq!(found.model_name, "Painter");
        assert_eq!(found.machine, "Beta");
        assert!(found.remote);
        assert_eq!(found.setting("strength"), Some("0.50"));
        assert_eq!(found.setting("art_style"), Some("ink"));
        assert_eq!(found.setting("negative_prompt"), Some("blur"));
        request.strength = None;
        let found = remote_generation(None, "painter", &output, &settings, &request, 2, &path);
        assert_eq!(found.model_name, "painter");
        assert_eq!(found.setting("reference_images"), Some("2"));
    }
}

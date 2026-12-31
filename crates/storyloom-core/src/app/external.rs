//! Runs conversation replies on API providers and command-line tools.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::guard::Subject;
use super::{ImageBatch, Runtime};
use crate::chats::ChatTurn;
use crate::error::{Error, Result};
use crate::generate::{GenerateRequest, GenerateResult};
use crate::hardware::DeviceKind;
use crate::image_generation::{self, ImageGeneration};
use crate::image_job;
use crate::media::{MediaRequest, MediaResult};
use crate::providers::{self, media};
use crate::references::{self, ReferencePhoto, ReferenceReport};
use crate::safety::{SafetyMedia, SafetyRequest};
use crate::settings::Settings;
use crate::tool_chat::{self, ToolCall, ToolChat, ToolReply};

impl Runtime {
    pub(super) fn external_text(
        &self,
        request: GenerateRequest,
        settings: &Settings,
        turns: &[ChatTurn],
        on_chunk: &mut dyn FnMut(&str) -> Result<()>,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<GenerateResult> {
        self.external_generation(request, settings, turns, None, on_chunk, on_status)
            .map(|(result, _)| result)
    }

    pub(super) fn external_tools(
        &self,
        request: GenerateRequest,
        settings: &Settings,
        chat: &ToolChat,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<ToolReply> {
        let (result, calls) = self.external_generation(
            request,
            settings,
            &[],
            Some(chat),
            &mut |_| Ok(()),
            on_status,
        )?;
        Ok(match calls {
            _ if result.stopped => ToolReply::default(),
            Some(calls) => ToolReply {
                content: result.text,
                calls,
            },
            None => tool_chat::from_text(&result.text),
        })
    }

    fn external_generation(
        &self,
        request: GenerateRequest,
        settings: &Settings,
        turns: &[ChatTurn],
        tools: Option<&ToolChat>,
        on_chunk: &mut dyn FnMut(&str) -> Result<()>,
        on_status: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<(GenerateResult, Option<Vec<ToolCall>>)> {
        let id = request.model_id.clone().unwrap_or_default();
        if request.prompt.trim().is_empty() {
            return Err(Error::msg("prompt is empty"));
        }
        let mut settings = self.adapted_settings(settings.clone(), &id);
        if tools.is_some() {
            settings.max_tokens = settings.max_tokens.max(tool_chat::HELPER_TOKENS);
            settings.temperature = settings.temperature.min(0.3);
        }
        let cancel = self.text_cancel();
        on_status("thinking")?;
        let mut wrote = false;
        let reply = providers::generate(
            &self.paths,
            if request.image_path.is_some() {
                providers::consent::Purpose::ImageRecognition
            } else {
                providers::consent::Purpose::Conversation
            },
            &id,
            &request.prompt,
            turns,
            &settings,
            request.image_path.as_deref().map(Path::new),
            tools,
            &cancel,
            &mut |chunk| {
                if !wrote {
                    wrote = true;
                    on_status("")?;
                }
                on_chunk(chunk)
            },
        );
        let _ = on_status("");
        if !crate::scheduler::is_background() {
            let _ = crate::runners::clear_stop(&self.paths.generate_stop_path());
        }
        let reply = reply?;
        let runner_id = providers::split_id(&id).map(|(_, owner, _)| owner.to_string())?;
        Ok((
            GenerateResult {
                text: reply.text,
                device: DeviceKind::Cpu,
                runner_id,
                model_id: id,
                offline: false,
                stopped: reply.stopped,
            },
            reply.calls,
        ))
    }
}

/// Waits for a provider call and gives up as soon as the work is stopped.
fn waiting<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
    stopped: &dyn Fn() -> bool,
    stop: &str,
) -> Result<T> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    loop {
        if stopped() {
            return Err(Error::msg(stop));
        }
        match receiver.recv_timeout(Duration::from_millis(50)) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(Error::msg("the provider call stopped"))
            }
        }
    }
}

impl Runtime {
    fn store_external(
        &self,
        id: &str,
        prompt: &str,
        image_source: Option<bool>,
        extension: &str,
        bytes: &[u8],
    ) -> Result<MediaResult> {
        let kind = if image_source.is_some() {
            "image"
        } else {
            "audio"
        };
        let stamp = || {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|value| value.as_micros())
                .unwrap_or(0)
        };
        let dir = self.paths.outputs_dir();
        let mut path = dir.join(format!("{kind}-{}.{extension}", stamp()));
        while path.exists() {
            std::thread::sleep(Duration::from_millis(1));
            path = dir.join(format!("{kind}-{}.{extension}", stamp()));
        }
        if let Some(derived) = image_source {
            self.safety
                .publish_image(&self.paths, &path, bytes, derived)?;
        } else {
            std::fs::write(&path, bytes)?;
        }
        Ok(MediaResult {
            path,
            prompt: prompt.into(),
            kind: kind.into(),
            device: DeviceKind::Cpu,
            runner_id: providers::split_id(id)?.1.to_string(),
            model_id: id.into(),
            offline: false,
        })
    }

    pub(super) fn external_images(
        &self,
        id: &str,
        request: &MediaRequest,
        settings: &Settings,
        subject: Subject<'_>,
        count: u32,
        finished: &mut dyn FnMut(&MediaResult) -> Result<()>,
    ) -> Result<ImageBatch> {
        if request.prompt.trim().is_empty() {
            return Err(Error::msg("prompt is empty"));
        }
        let model = providers::model(&self.paths, id)?;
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
        let inputs: Vec<PathBuf> = photos
            .iter()
            .take(4)
            .map(|photo| PathBuf::from(&photo.path))
            .collect();
        let prompt = references::runner_prompt_with(&request.prompt, &settings.image_prompts);
        self.check_final_image_prompt(settings, request, &request.prompt, subject.age)?;
        let screened = SafetyRequest::screening(
            SafetyMedia::Image,
            &prompt,
            request.negative.as_deref(),
            None,
            &inputs,
            settings,
        )
        .with_paths(&self.paths);
        self.safety.check(&screened)?;
        let derived =
            crate::safety::request_real_photo(&self.paths, request) || screened.uses_real_photo();
        crate::logging::event(
            &self.paths,
            "provider",
            "image",
            crate::logging::LogLevel::Debug,
            "dispatch",
            Some((id, &prompt)),
        );
        let mut batch = ImageBatch::new(ReferenceReport::default());
        for index in 1..=count {
            image_job::set_count(&self.paths, index, count);
            image_job::check_stopped(&self.paths)?;
            let (paths, model_id, asked, sent) = (
                self.paths.clone(),
                id.to_string(),
                prompt.clone(),
                inputs.clone(),
            );
            let (width, height) = (settings.image_width, settings.image_height);
            let picture = waiting(
                move || {
                    let sent: Vec<&Path> = sent.iter().map(PathBuf::as_path).collect();
                    media::image(&paths, &model_id, &asked, width, height, &sent)
                },
                &|| image_job::check_stopped(&self.paths).is_err(),
                image_job::IMAGE_STOPPED,
            )?;
            let image = self.store_external(
                id,
                &request.prompt,
                Some(derived),
                picture.extension,
                &picture.bytes,
            )?;
            batch.report = ReferenceReport {
                used: photos.iter().take(picture.references).cloned().collect(),
                total: photos.len(),
                missing_projector: false,
            };
            references::save_for_request(&self.paths, &image.path, &photos, &batch.report)?;
            let mut generation = ImageGeneration {
                model_id: id.into(),
                model_name: model.name.clone(),
                runner: image.runner_id.clone(),
                prompt: prompt.clone(),
                ..ImageGeneration::default()
            };
            if picture.references > 0 {
                generation.set("reference_images", picture.references.to_string());
            }
            image_generation::app_choices(
                &mut generation,
                &request.prompt,
                &settings.image_prompts,
                settings.adapt,
            );
            image_generation::save(&self.paths, &image.path, &generation)?;
            finished(&image)?;
            batch.images.push(image);
        }
        Ok(batch)
    }

    pub(super) fn external_audio(&self, id: &str, prompt: &str) -> Result<MediaResult> {
        if prompt.trim().is_empty() {
            return Err(Error::msg("prompt is empty"));
        }
        let cancel = self.text_cancel();
        let (paths, model_id, asked) = (self.paths.clone(), id.to_string(), prompt.to_string());
        let made = waiting(
            move || media::speech(&paths, &model_id, &asked),
            &cancel,
            crate::scheduler::STOPPED,
        );
        if !crate::scheduler::is_background() {
            let _ = crate::runners::clear_stop(&self.paths.generate_stop_path());
        }
        let (bytes, extension) = made?;
        self.store_external(id, prompt, None, extension, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_stops_and_reports_a_lost_call() {
        assert_eq!(waiting(|| Ok(1), &|| false, "stop").unwrap(), 1);
        assert_eq!(
            waiting(|| Ok(1), &|| true, "stop").unwrap_err().to_string(),
            "stop"
        );
        let lost = waiting::<()>(|| panic!("lost"), &|| false, "stop").unwrap_err();
        assert_eq!(lost.to_string(), "the provider call stopped");
    }
}

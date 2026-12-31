//! Lends this machine's content guard model to the safety checkers.

use super::Runtime;
use crate::chats::ChatTurn;
use crate::error::{Error, Result};
use crate::generate::GenerateRequest;
use crate::guard::{self, Family, Verdict};
use crate::media::MediaRequest;
use crate::models::InstalledModel;
use crate::paths::AppPaths;
use crate::providers::{self, media};
use crate::runners::CancelCheck;
use crate::safety::{
    GuardHost, GuardRun, GuardSession, PromptLayout, SafetyDepth, SafetyMedia, SafetyRequest,
};
use crate::settings::Settings;

/// What the safety checks know about the profile behind an image request.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Subject<'a> {
    pub age: Option<&'a str>,
    pub layout: Option<&'a PromptLayout>,
}

impl<'a> Subject<'a> {
    pub fn aged(age: Option<&'a str>) -> Self {
        Self { age, layout: None }
    }

    pub fn profile(age: &'a str, layout: &'a PromptLayout) -> Self {
        Self {
            age: Some(age),
            layout: Some(layout),
        }
    }
}

struct GuardCancel<'a> {
    paths: &'a AppPaths,
    stop: crate::scheduler::GenerationCancel,
}

impl CancelCheck for GuardCancel<'_> {
    fn cancelled(&self) -> bool {
        self.stop.cancelled() || crate::image_job::check_stopped(self.paths).is_err()
    }
}

struct RuntimeGuard<'a> {
    runtime: &'a Runtime,
    prompt: &'a str,
}

impl GuardHost for RuntimeGuard<'_> {
    fn run(&self, check: &mut dyn FnMut(&GuardSession<'_>) -> Result<Verdict>) -> GuardRun {
        let runtime = self.runtime;
        let settings = match runtime.settings() {
            Ok(settings) => settings,
            Err(error) => return GuardRun::Stopped(error),
        };
        let result = match guard::chosen(&runtime.paths, &settings) {
            Ok(None) => return GuardRun::Absent,
            Ok(Some(model)) => self.open(&model, &settings, check),
            Err(error) => Err(error),
        };
        if let Err(error) = crate::image_job::check_stopped(&runtime.paths) {
            return GuardRun::Stopped(error);
        }
        match result {
            Err(error)
                if matches!(
                    error.to_string().as_str(),
                    crate::scheduler::STOPPED | crate::scheduler::PREEMPTED
                ) =>
            {
                GuardRun::Stopped(Error::msg(crate::image_job::IMAGE_STOPPED))
            }
            result => GuardRun::Done(result),
        }
    }
}

impl RuntimeGuard<'_> {
    fn open(
        &self,
        model: &InstalledModel,
        settings: &Settings,
        check: &mut dyn FnMut(&GuardSession<'_>) -> Result<Verdict>,
    ) -> Result<Verdict> {
        let runtime = self.runtime;
        if providers::is_external(&model.id) {
            return self.open_external(model, settings, check);
        }
        let target = GenerateRequest {
            prompt: self.prompt.into(),
            model_id: Some(model.id.clone()),
            image_path: None,
        };
        let (runner, model, run, device) =
            runtime.generation_target_with(&target, guard::run_settings(settings))?;
        let Some(permit) = runtime.wait_for_text(&model, &run, &mut |_| Ok(()))? else {
            return Err(Error::msg(crate::scheduler::STOPPED));
        };
        let cancel = GuardCancel {
            paths: &runtime.paths,
            stop: crate::scheduler::GenerationCancel::new(
                runtime.paths.generate_stop_path(),
                &permit,
            ),
        };
        let family = guard::family(&model);
        let processes = runtime.processes.as_ref();
        let ask = |prompt: &str, turn: &ChatTurn| {
            let result = match family {
                Family::Llama { .. } => {
                    let raw = Settings {
                        thinking: crate::thinking::ThinkingChoice::Raw,
                        ..run.clone()
                    };
                    let mut quiet = |_: &str| Ok(());
                    let kept = crate::resident::generate_kept(
                        &runner,
                        &model,
                        prompt,
                        &raw,
                        device,
                        &cancel,
                        &mut quiet,
                        &mut || Ok(()),
                        &mut |_| Ok(()),
                    )?;
                    match kept {
                        Some(result) => result,
                        None => crate::generate::generate_stream(
                            &runner, &model, processes, prompt, &raw, device, &cancel, &mut quiet,
                        )?,
                    }
                }
                Family::Own | Family::Policy => {
                    let kept = crate::resident::generate_kept_chat(
                        &runner,
                        &model,
                        &turn.content,
                        std::slice::from_ref(turn),
                        &run,
                        device,
                        &cancel,
                        &mut |_: &str| Ok(()),
                        &mut || Ok(()),
                        &mut |_| Ok(()),
                    )?;
                    match kept {
                        Some(result) => result,
                        None => crate::generate::generate_turn(
                            &runner,
                            &model,
                            processes,
                            &turn.content,
                            &run,
                            device,
                            &cancel,
                        )?,
                    }
                }
            };
            if permit.preempted() {
                return Err(Error::msg(crate::scheduler::PREEMPTED));
            }
            if result.stopped || cancel.cancelled() {
                return Err(Error::msg(crate::scheduler::STOPPED));
            }
            Ok(result.text)
        };
        let logged_ask = |prompt: &str, turn: &ChatTurn| {
            let log = crate::logging::Operation::start(
                &runtime.paths,
                "model",
                "guard",
                Some((&model.id, prompt, turn)),
            );
            let result = ask(prompt, turn);
            log.finish(&result);
            result
        };
        check(&GuardSession {
            family,
            settings,
            ask: &logged_ask,
        })
    }

    fn open_external(
        &self,
        model: &InstalledModel,
        settings: &Settings,
        check: &mut dyn FnMut(&GuardSession<'_>) -> Result<Verdict>,
    ) -> Result<Verdict> {
        let paths = &self.runtime.paths;
        let moderation = media::moderates(&model.id);
        // Moderation endpoints take the plain request, like models with their own template.
        let family = if moderation {
            Family::Own
        } else {
            guard::family(model)
        };
        let mut run = guard::run_settings(settings);
        run.top_k = 0;
        if family == Family::Policy {
            // Reasoning guard models spend tokens before they answer.
            run.max_tokens = run.max_tokens.max(1024);
        }
        let stop = paths.generate_stop_path();
        let cancel = || stop.exists() || crate::image_job::check_stopped(paths).is_err();
        let ask = |_: &str, turn: &ChatTurn| {
            if cancel() {
                return Err(Error::msg(crate::scheduler::STOPPED));
            }
            if moderation {
                let log = crate::logging::Operation::start(
                    paths,
                    "provider",
                    "moderation",
                    Some((&model.id, turn)),
                );
                let result = media::moderate(paths, &model.id, &turn.content);
                log.finish(&result);
                return result;
            }
            let reply = providers::generate(
                paths,
                providers::consent::Purpose::Guard,
                &model.id,
                &turn.content,
                std::slice::from_ref(turn),
                &run,
                None,
                None,
                &cancel,
                &mut |_| Ok(()),
            )?;
            if reply.stopped {
                return Err(Error::msg(crate::scheduler::STOPPED));
            }
            Ok(reply.text)
        };
        check(&GuardSession {
            family,
            settings,
            ask: &ask,
        })
    }
}

impl Runtime {
    pub fn install_recommended_model(&self, kind: &str) -> Result<crate::recommended::Installed> {
        crate::recommended::install(&self.paths, kind, |repo, file| {
            self.download_hub_model(repo, file)
        })
    }

    pub fn install_recommended_model_controlled(
        &self,
        kind: &str,
    ) -> Result<crate::recommended::Installed> {
        crate::recommended::install(&self.paths, kind, |repo, file| {
            self.download_hub_model_controlled(repo, file)
        })
    }

    /// Runs the safety checker chosen for this request.
    pub(super) fn check_safety(
        &self,
        media: SafetyMedia,
        depth: SafetyDepth,
        settings: &Settings,
        request: &MediaRequest,
        age: Option<&str>,
    ) -> Result<()> {
        self.check_safety_request(SafetyRequest::from_media(
            media, depth, request, age, settings,
        ))
    }

    pub(super) fn check_image_safety(
        &self,
        settings: &Settings,
        request: &MediaRequest,
        subject: Subject<'_>,
    ) -> Result<()> {
        let mut safety = SafetyRequest::from_media(
            SafetyMedia::Image,
            SafetyDepth::Full,
            request,
            subject.age,
            settings,
        );
        safety.layout = subject.layout;
        self.check_safety_request(safety)
    }

    pub(super) fn check_safety_request(&self, request: SafetyRequest<'_>) -> Result<()> {
        let guard = RuntimeGuard {
            runtime: self,
            prompt: request.prompt,
        };
        self.safety
            .check(&request.with_paths(&self.paths).with_guard(&guard))
    }
}

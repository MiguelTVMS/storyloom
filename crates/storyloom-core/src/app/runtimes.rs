use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{json, Value};

use super::{Runtime, AUDIO_MODEL_ID};
use crate::catalog::{recommend, runner_by_id, runner_supported, ModelFormat, GGUF_TTS_MODEL_ID};
use crate::error::{Error, Result};
use crate::generate::GenerateResult;
use crate::hardware::DeviceKind;
use crate::mock::{is_mock_model, MOCK_RUNNER_ID};
use crate::model_runtime::{runner_id, sees_images, Cancellable};
use crate::models::{list_installed_models, model_file, model_present, InstalledModel};
use crate::paths::AppPaths;
use crate::providers::{self, registry, ProviderAction};
use crate::runners::{ensure_runner, CancelCheck, InstalledRunner, ProcessRunner};
use crate::settings::Settings;

thread_local! {
    static PROVISION_IN_TESTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this process installs a missing runner when a model needs it.
pub(super) fn automatic() -> bool {
    crate::python_env::desktop() || (cfg!(test) && PROVISION_IN_TESTS.with(|on| on.get()))
}

/// The runners being set up after Local was added, per data folder.
static LOCAL_RUNNERS: Mutex<Option<HashMap<PathBuf, Value>>> = Mutex::new(None);

fn set_local_runners(paths: &AppPaths, installing: bool, errors: &[String]) {
    let mut all = LOCAL_RUNNERS.lock().unwrap_or_else(|err| err.into_inner());
    all.get_or_insert_with(HashMap::new).insert(
        paths.home.clone(),
        json!({ "installing": installing, "errors": errors }),
    );
}

pub fn local_runners_state(paths: &AppPaths) -> Value {
    let all = LOCAL_RUNNERS.lock().unwrap_or_else(|err| err.into_inner());
    all.as_ref()
        .and_then(|all| all.get(&paths.home).cloned())
        .unwrap_or_else(|| json!({ "installing": false, "errors": [] }))
}

/// Refuses runner downloads until the Local provider is added.
pub(crate) fn require_local(paths: &AppPaths) -> Result<()> {
    if automatic() && !registry::local_registered(paths) {
        return Err(Error::msg(format!(
            "add the {} provider first",
            registry::LOCAL
        )));
    }
    Ok(())
}

/// The runners this computer's runtime choices use, with the recommended one first.
pub(super) fn local_runner_ids(
    hardware: &crate::hardware::HardwareInfo,
    settings: &Settings,
) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let wanted = [
        recommend(hardware).preferred_runner,
        settings.runtime_gguf.clone(),
        settings.runtime_mlx.clone(),
        settings.runtime_vision.clone(),
        settings.runtime_image.clone(),
        settings.runtime_audio.clone(),
    ];
    for id in wanted {
        let usable = id != MOCK_RUNNER_ID
            && runner_by_id(&id).is_ok_and(|spec| runner_supported(hardware, &spec));
        if usable && !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// Support for a model already on disk, whose catalog entry may not list its files.
pub(super) fn installed_supported(
    hardware: &crate::hardware::HardwareInfo,
    status: &crate::models::ModelStatus,
) -> Option<bool> {
    let path = status
        .path
        .as_deref()
        .filter(|_| status.installed && status.spec.files.is_empty())?;
    let id = match status.spec.format {
        ModelFormat::Audio if crate::model_runtime::gguf_audio_dir(path) => "llama.cpp",
        ModelFormat::Image if crate::model_runtime::mflux_dir(path) => "mflux",
        _ => return None,
    };
    Some(runner_by_id(id).is_ok_and(|spec| runner_supported(hardware, &spec)))
}

impl Runtime {
    /// Runs a provider action and starts setting up the local runners when Local is added.
    pub fn provider_action(&self, action: ProviderAction) -> Result<Value> {
        let adding_local = matches!(&action, ProviderAction::Register { provider } if provider == registry::LOCAL)
            && !registry::local_registered(&self.paths);
        let mut view = providers::act(&self.paths, action)?;
        if adding_local && automatic() && !self.mocks_active()? {
            set_local_runners(&self.paths, true, &[]);
            if cfg!(test) {
                self.install_local_runners();
            } else {
                let paths = self.paths.clone();
                std::thread::spawn(move || {
                    let runtime = Runtime::with_parts(
                        paths,
                        Box::new(crate::hardware::SystemProbe),
                        Box::new(crate::fetch::HttpDownloader),
                        Box::new(crate::runners::StdProcessRunner),
                    );
                    runtime.install_local_runners();
                });
            }
            view["local_runners"] = local_runners_state(&self.paths);
        }
        Ok(view)
    }

    fn install_local_runners(&self) {
        let hardware = self.hardware();
        let settings = self.settings().unwrap_or_default();
        let mut errors = Vec::new();
        for id in local_runner_ids(&hardware, &settings) {
            if let Err(err) = ensure_runner(
                &self.paths,
                &hardware,
                self.downloader.as_ref(),
                self.processes.as_ref(),
                &id,
            ) {
                errors.push(format!("{id}: {err}"));
            }
        }
        set_local_runners(&self.paths, false, &errors);
    }

    pub(crate) fn sees_images(&self, id: &str) -> bool {
        if id.trim().is_empty() {
            return false;
        }
        if crate::providers::is_external(id) {
            return crate::providers::saved_model(&self.paths, id).is_ok_and(|model| model.vision);
        }
        if crate::network::is_remote(id) {
            return self.usable_model(id).is_ok()
                && crate::network::remote_sees_images(&self.paths, id);
        }
        model_file(&self.paths, id).is_ok_and(|model| sees_images(&model))
    }

    pub(super) fn default_audio_model(&self) -> Result<&'static str> {
        let installed = list_installed_models(&self.paths)?;
        let has = |id: &str| {
            installed
                .iter()
                .any(|model| model.id == id && model_present(model))
        };
        if has(AUDIO_MODEL_ID) || (!has(GGUF_TTS_MODEL_ID) && self.hardware().apple_silicon) {
            Ok(AUDIO_MODEL_ID)
        } else {
            Ok(GGUF_TTS_MODEL_ID)
        }
    }

    /// Installs the runner this model needs and the small files it is missing.
    pub(super) fn provision(
        &self,
        model: &InstalledModel,
        settings: &Settings,
    ) -> Result<Option<InstalledRunner>> {
        if is_mock_model(&model.id) || model.format == ModelFormat::Embedding {
            return Ok(None);
        }
        require_local(&self.paths)?;
        let hardware = self.hardware();
        let id = runner_id(model, settings);
        if !runner_by_id(id).is_ok_and(|spec| runner_supported(&hardware, &spec)) {
            return Ok(None);
        }
        let runner = ensure_runner(
            &self.paths,
            &hardware,
            self.downloader.as_ref(),
            self.processes.as_ref(),
            id,
        )?;
        if runner.id == "kokoro" {
            let _one = crate::python_env::installing();
            let _ = crate::runners::refresh_audio(&runner, self.processes.as_ref());
            let _ = self.add_voices(model);
        }
        if model.format == ModelFormat::Mlx && sees_images(model) {
            let _ = self.add_processor(model);
        }
        if runner.id == "mlx" && model.format == ModelFormat::Mlx {
            crate::runners::refresh_mlx(&runner, model, self.processes.as_ref())?;
        }
        Ok(Some(runner))
    }

    pub(crate) fn provisioned(&self, model: InstalledModel) -> InstalledModel {
        if automatic() {
            if let Ok(settings) = self.settings() {
                // A runner that fails to install now is tried again when the model is used.
                let _ = self.provision(&model, &settings);
            }
        }
        model
    }

    fn add_voices(&self, model: &InstalledModel) -> Result<()> {
        let voice = model.path.join("voices").join("pf_dora.safetensors");
        if model.id != AUDIO_MODEL_ID || voice.exists() {
            return Ok(());
        }
        let spec = crate::catalog::model_by_id(AUDIO_MODEL_ID)?;
        for file in spec.files.iter().filter(|file| file.starts_with("voices/")) {
            let dest = model.path.join(file);
            if dest.exists() {
                continue;
            }
            std::fs::create_dir_all(model.path.join("voices"))?;
            self.downloader.download(&spec.file_url(file), &dest)?;
        }
        Ok(())
    }

    fn add_processor(&self, model: &InstalledModel) -> Result<()> {
        static CHECKED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
        let checked = || CHECKED.lock().unwrap_or_else(|err| err.into_inner());
        let described = [
            "preprocessor_config.json",
            "processor_config.json",
            "processor.json",
        ]
        .iter()
        .any(|name| model.path.join(name).exists());
        if described || checked().contains(&model.path) {
            return Ok(());
        }
        checked().push(model.path.clone());
        crate::hub::add_vision_files(self.downloader.as_ref(), model, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn read_image(
        &self,
        runner: &InstalledRunner,
        model: &InstalledModel,
        processes: &dyn ProcessRunner,
        prompt: &str,
        image: &Path,
        settings: &Settings,
        device: DeviceKind,
        cancel: &dyn CancelCheck,
    ) -> Result<GenerateResult> {
        if model.format == ModelFormat::Mlx
            && sees_images(model)
            && image.is_file()
            && !prompt.trim().is_empty()
        {
            match crate::resident::generate_kept_image(
                runner, model, prompt, image, settings, device, cancel,
            ) {
                Ok(Some(result)) => return Ok(result),
                Err(err) if cancel.cancelled() => return Err(err),
                _ => crate::resident::release_model(),
            }
        }
        let processes = Cancellable {
            inner: processes,
            cancel,
        };
        crate::media::generate_vision(runner, model, &processes, prompt, image, settings, device)
    }

    pub(super) fn install_speech_for(&self, apple_silicon: bool) -> Result<()> {
        require_local(&self.paths)?;
        let mlx = crate::speech::uses_mlx(&self.paths, apple_silicon);
        let runner = ensure_runner(
            &self.paths,
            &self.hardware(),
            self.downloader.as_ref(),
            self.processes.as_ref(),
            if mlx { "kokoro" } else { "llama.cpp" },
        )?;
        if mlx {
            {
                let _one = crate::python_env::installing();
                crate::runners::refresh_audio(&runner, self.processes.as_ref())?;
            }
            crate::speech::download_mlx(&self.paths, self.downloader.as_ref())
        } else {
            crate::speech::download_local(&self.paths, self.downloader.as_ref())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::Downloader;
    use crate::generate::GenerateRequest;
    use crate::hardware::HardwareProbe;
    use crate::model_runtime::tests::{installed, mflux_folder, weights};
    use crate::runners::ProcessOutput;

    struct Mac;
    impl HardwareProbe for Mac {
        fn os(&self) -> String {
            "macos".into()
        }
        fn arch(&self) -> String {
            "aarch64".into()
        }
        fn sysctl(&self, key: &str) -> Option<String> {
            match key {
                "machdep.cpu.brand_string" => Some("Apple M5 Max".into()),
                "hw.memsize" => Some("137438953472".into()),
                "hw.optional.arm64" => Some("1".into()),
                _ => None,
            }
        }
        fn displays_json(&self) -> Option<String> {
            Some(r#"{"SPDisplaysDataType":[{"sppci_model":"Apple M5 Max","spdisplays_mtlgpufamilysupport":"Metal 4"}]}"#.into())
        }
    }

    struct Any;
    impl Downloader for Any {
        fn download(&self, _url: &str, dest: &Path) -> Result<u64> {
            std::fs::write(dest, b"data")?;
            Ok(4)
        }
    }

    struct Talk;
    impl ProcessRunner for Talk {
        fn run_env(
            &self,
            _p: &str,
            _a: &[String],
            _c: Option<&PathBuf>,
            _e: &[(String, String)],
        ) -> Result<ProcessOutput> {
            Ok(ProcessOutput {
                status: 0,
                stdout: "Red.".into(),
                stderr: String::new(),
            })
        }
    }

    fn runner(paths: &AppPaths, id: &str) -> InstalledRunner {
        let dir = paths.runners_dir().join(id);
        let bin = dir
            .join("venv")
            .join(if cfg!(windows) { "Scripts" } else { "bin" });
        std::fs::create_dir_all(&bin).unwrap();
        let name = |base: &str| {
            bin.join(if cfg!(windows) {
                format!("{base}.exe")
            } else {
                base.into()
            })
        };
        std::fs::write(name("tool"), b"x").unwrap();
        std::fs::write(name("python"), b"x").unwrap();
        let runner = InstalledRunner {
            id: id.into(),
            name: id.into(),
            version: "1".into(),
            formats: Vec::new(),
            install_dir: dir,
            binary: name("tool"),
        };
        let mut all = crate::runners::load_installed(paths).unwrap();
        all.push(runner.clone());
        crate::runners::save_installed(paths, &all).unwrap();
        runner
    }

    fn model(paths: &AppPaths, id: &str, format: ModelFormat) -> InstalledModel {
        let path = paths.models_dir().join(id.replace([':', '/'], "_"));
        std::fs::create_dir_all(&path).unwrap();
        InstalledModel {
            id: id.into(),
            ..installed(format, &path)
        }
    }

    #[test]
    fn runners_wait_for_the_local_provider() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let runtime =
            Runtime::with_parts(paths.clone(), Box::new(Mac), Box::new(Any), Box::new(Talk));
        PROVISION_IN_TESTS.with(|on| on.set(true));
        assert!(runtime.install_runner("llama.cpp").is_err());
        assert!(runtime.install_speech_for(true).is_err());
        let chat = model(&paths, "chat", ModelFormat::Gguf);
        assert!(runtime.provision(&chat, &Settings::default()).is_err());
        assert!(!runtime.memory_embedding_plan().unwrap().needed);
        runtime.ensure_memory_embedding().unwrap();
        assert_eq!(local_runners_state(&paths)["installing"], false);

        let view = runtime
            .provider_action(ProviderAction::Register {
                provider: "local".into(),
            })
            .unwrap();
        assert_eq!(view["registered"][0]["id"], "local");
        assert_eq!(view["local_runners"]["installing"], false);
        let ids = local_runner_ids(&runtime.hardware(), &Settings::default());
        assert_eq!(ids[0], "mlx");
        assert!(ids.contains(&"llama.cpp".to_string()));
        let again = runtime
            .provider_action(ProviderAction::Register {
                provider: "local".into(),
            })
            .unwrap();
        assert_eq!(again["registered"].as_array().unwrap().len(), 1);
        assert!(require_local(&paths).is_ok());
        PROVISION_IN_TESTS.with(|on| on.set(false));
    }

    #[test]
    fn provisions_runners_and_reads_images_with_chat_models() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let runtime =
            Runtime::with_parts(paths.clone(), Box::new(Mac), Box::new(Any), Box::new(Talk));
        assert_eq!(runtime.default_audio_model().unwrap(), AUDIO_MODEL_ID);
        let chatterbox = model(&paths, GGUF_TTS_MODEL_ID, ModelFormat::Audio);
        std::fs::write(chatterbox.path.join("voice.gguf"), b"g").unwrap();
        std::fs::write(chatterbox.path.join("mmproj.gguf"), b"g").unwrap();
        crate::models::register_installed_model(&paths, chatterbox.clone()).unwrap();
        assert_eq!(runtime.default_audio_model().unwrap(), GGUF_TTS_MODEL_ID);

        let settings = Settings::default();
        let mock = InstalledModel {
            id: crate::catalog::MOCK_CHAT_MODEL_ID.into(),
            ..chatterbox.clone()
        };
        assert!(runtime.provision(&mock, &settings).unwrap().is_none());
        let unknown = Settings {
            runtime_image: "unknown".into(),
            ..Settings::default()
        };
        let flux = model(&paths, "imported", ModelFormat::Image);
        std::fs::write(flux.path.join("x"), b"x").unwrap();
        assert!(runtime.provision(&flux, &unknown).unwrap().is_none());
        mflux_folder(&flux.path);

        let kokoro = runner(&paths, "kokoro");
        let audio = model(&paths, AUDIO_MODEL_ID, ModelFormat::Audio);
        std::fs::write(audio.path.join("config.json"), b"{}").unwrap();
        crate::models::register_installed_model(&paths, audio.clone()).unwrap();
        assert_eq!(
            runtime.provision(&audio, &settings).unwrap().unwrap().id,
            "kokoro"
        );
        assert!(audio.path.join("voices/pf_dora.safetensors").exists());
        runtime.provision(&audio, &settings).unwrap();
        assert!(kokoro.install_dir.join("packages-ready").exists());

        runner(&paths, "mlx");
        let chat = model(&paths, "hf:mlx:org/seeing", ModelFormat::Mlx);
        std::fs::write(
            chat.path.join("config.json"),
            r#"{"model_type":"qwen3_5","vision_config":{}}"#,
        )
        .unwrap();
        weights(&chat.path.join("model.safetensors"), &["vision_tower.w"]);
        crate::models::register_installed_model(&paths, chat.clone()).unwrap();
        PROVISION_IN_TESTS.with(|on| on.set(true));
        assert_eq!(runtime.provisioned(chat.clone()).id, chat.id);
        let photo = dir.path().join("photo.png");
        std::fs::write(&photo, b"png").unwrap();
        let seen = runtime.generate(GenerateRequest {
            prompt: "Color?".into(),
            model_id: Some(chat.id.clone()),
            image_path: Some(photo.to_string_lossy().into()),
        });
        PROVISION_IN_TESTS.with(|on| on.set(false));
        assert_eq!(seen.unwrap().text, "Red.");
        assert!(runtime.sees_images(&chat.id));
        assert!(!runtime.sees_images(""));
        assert!(!runtime.sees_images("remote:machine:model"));
        let refused = runtime.generate(GenerateRequest {
            prompt: "Color?".into(),
            model_id: Some(AUDIO_MODEL_ID.into()),
            image_path: Some(photo.to_string_lossy().into()),
        });
        assert!(refused.is_err());

        let mut imported = InstalledModel {
            id: "mine".into(),
            ..chatterbox
        };
        crate::models::register_installed_model(&paths, imported.clone()).unwrap();
        imported.id = "flux-import".into();
        imported.format = ModelFormat::Image;
        imported.path = flux.path;
        crate::models::register_installed_model(&paths, imported).unwrap();
        let status = runtime.status().unwrap();
        for id in ["mine", "flux-import"] {
            assert!(status
                .models
                .iter()
                .any(|item| item.spec.id == id && item.supported));
        }

        assert!(runtime.install_speech_model().unwrap().local_installed);
        runner(&paths, "llama.cpp");
        runtime.install_speech_for(false).unwrap();
        assert!(paths.speech_dir().join("local").is_dir());
    }
}

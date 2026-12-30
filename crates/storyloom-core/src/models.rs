use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::catalog::{model_by_id, model_catalog, ModelFormat, ModelSpec};
use crate::error::{Error, Result};
use crate::fetch::{
    adopt_legacy_part, discard_partial, legacy_part_path, saved_bytes, DownloadControl, Downloader,
};
use crate::paths::AppPaths;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledModel {
    pub id: String,
    pub name: String,
    pub format: ModelFormat,
    pub path: PathBuf,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelStatus {
    pub spec: ModelSpec,
    pub installed: bool,
    #[serde(default)]
    pub missing: bool,
    pub path: Option<PathBuf>,
    #[serde(default = "supported_by_default")]
    pub supported: bool,
    /// Whether an installed model can read images. Unknown for models not downloaded yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sees_images: Option<bool>,
    /// "guard" for a content guard model from an API provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_type: Option<String>,
}

fn supported_by_default() -> bool {
    true
}

pub fn load_installed(paths: &AppPaths) -> Result<Vec<InstalledModel>> {
    let path = paths.installed_models_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

pub fn save_installed(paths: &AppPaths, models: &[InstalledModel]) -> Result<()> {
    paths.ensure_layout()?;
    crate::paths::write_replacing(
        &paths.installed_models_path(),
        serde_json::to_string_pretty(models)?,
    )?;
    Ok(())
}

pub fn list_models(paths: &AppPaths) -> Result<Vec<ModelStatus>> {
    let installed = load_installed(paths)?;
    let mut listed: Vec<ModelStatus> = model_catalog()
        .into_iter()
        .chain(crate::model_options::extra_specs())
        .map(|spec| {
            let found = installed.iter().find(|item| item.id == spec.id);
            let present = found.is_some_and(model_present);
            ModelStatus {
                installed: present,
                missing: found.is_some() && !present,
                path: found.map(|item| item.path.clone()),
                supported: true,
                provider_type: None,
                sees_images: found
                    .filter(|_| present)
                    .map(crate::model_runtime::sees_images),
                spec,
            }
        })
        .collect();
    for item in installed {
        if listed.iter().any(|status| status.spec.id == item.id) {
            continue;
        }
        let present = model_present(&item);
        listed.push(ModelStatus {
            installed: present,
            missing: !present,
            path: Some(item.path.clone()),
            supported: true,
            provider_type: None,
            sees_images: present.then(|| crate::model_runtime::sees_images(&item)),
            spec: spec_from_installed(&item),
        });
    }
    Ok(listed)
}

pub fn list_installed_models(paths: &AppPaths) -> Result<Vec<InstalledModel>> {
    load_installed(paths)
}

fn spec_from_installed(item: &InstalledModel) -> ModelSpec {
    let filename = item
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(&item.id)
        .to_string();
    ModelSpec {
        id: item.id.clone(),
        name: item.name.clone(),
        format: item.format,
        url: String::new(),
        filename,
        files: Vec::new(),
        size_bytes: item.size_bytes,
        smoke: false,
    }
}

pub fn download_model(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    id: &str,
) -> Result<InstalledModel> {
    download_model_with(paths, downloader, id, None)
}

pub fn download_model_with(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    id: &str,
    control: Option<&DownloadControl>,
) -> Result<InstalledModel> {
    if crate::mock::is_mock_model(id) {
        return crate::mock::install_model(paths, id);
    }
    let spec = model_by_id(id)?;
    download_spec_with(paths, downloader, &spec, control)
}

pub fn download_spec(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    spec: &ModelSpec,
) -> Result<InstalledModel> {
    download_spec_with(paths, downloader, spec, None)
}

pub fn download_spec_with(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    spec: &ModelSpec,
    control: Option<&DownloadControl>,
) -> Result<InstalledModel> {
    paths.ensure_layout()?;
    prepare_resume(paths, spec, control);
    if let Some(control) = control {
        control.check()?;
        if spec.size_bytes > 0 {
            control.set_total(spec.size_bytes);
        }
    }
    let dest = paths.model_path(&spec.filename);
    let size = if spec.is_directory() {
        download_directory(spec, downloader, &dest, control)?
    } else if let Some(size) = existing_size(&dest) {
        if accept_size(size, spec.size_bytes).is_ok() {
            if let Some(control) = control {
                control.set_bytes(size);
            }
            size
        } else {
            download_file(downloader, &spec.url, &dest, control)?
        }
    } else {
        download_file(downloader, &spec.url, &dest, control)?
    };
    accept_size(size, spec.size_bytes)?;
    let dest = if split_gguf(spec) {
        dest.join(&spec.files[0])
    } else {
        dest
    };
    if spec.format == ModelFormat::Gguf {
        crate::context_limit::reject_companion_gguf(&dest)?;
    }
    let installed = InstalledModel {
        id: spec.id.clone(),
        name: spec.name.clone(),
        format: spec.format,
        path: dest,
        size_bytes: size,
    };
    let mut all = load_installed(paths)?;
    all.retain(|item| item.id != installed.id);
    all.push(installed.clone());
    save_installed(paths, &all)?;
    Ok(installed)
}

/// A GGUF stored as several shards inside one folder.
pub fn split_gguf(spec: &ModelSpec) -> bool {
    matches!(spec.format, ModelFormat::Gguf | ModelFormat::Image)
        && spec
            .files
            .first()
            .is_some_and(|file| crate::download_options::shard_of(file).is_some())
}

fn model_files(dest: &PathBuf, spec: &ModelSpec) -> Vec<PathBuf> {
    let files: Vec<PathBuf> = spec.files.iter().map(|file| dest.join(file)).collect();
    for path in &files {
        let legacy = legacy_part_path(path);
        if !legacy.is_file() {
            continue;
        }
        let shared = files
            .iter()
            .filter(|other| **other == legacy || legacy_part_path(other) == legacy)
            .count();
        if shared == 1 {
            adopt_legacy_part(path);
        }
    }
    files
}

/// Counts what an unfinished download of this model already left on disk.
pub fn prepare_resume(paths: &AppPaths, spec: &ModelSpec, control: Option<&DownloadControl>) {
    let dest = paths.model_path(&spec.filename);
    if !spec.is_directory() {
        adopt_legacy_part(&dest);
        if let Some(control) = control {
            if existing_size(&dest).map_or(true, |size| accept_size(size, spec.size_bytes).is_err())
            {
                control.expect_resume(&dest);
            }
        }
        return;
    }
    let files = model_files(&dest, spec);
    let Some(control) = control.filter(|control| control.begin_model()) else {
        return;
    };
    let unfinished = files.iter().any(|path| existing_size(path).is_none());
    for path in &files {
        match existing_size(path) {
            Some(size) if unfinished => control.keep_saved(size),
            Some(size) => control.add_bytes(size),
            None => control.expect_resume(path),
        }
    }
}

/// Bytes of an unfinished model download that are already on disk.
pub fn downloaded_bytes(paths: &AppPaths, spec: &ModelSpec) -> u64 {
    let dest = paths.model_path(&spec.filename);
    if spec.is_directory() {
        return model_files(&dest, spec)
            .iter()
            .map(|path| existing_size(path).unwrap_or_else(|| saved_bytes(path)))
            .sum();
    }
    adopt_legacy_part(&dest);
    saved_bytes(&dest)
}

/// True when some file of this model is still partly downloaded.
pub fn has_partial(paths: &AppPaths, spec: &ModelSpec) -> bool {
    let dest = paths.model_path(&spec.filename);
    if spec.is_directory() {
        model_files(&dest, spec)
            .iter()
            .any(|path| saved_bytes(path) > 0)
    } else {
        downloaded_bytes(paths, spec) > 0
    }
}

fn download_file(
    downloader: &dyn Downloader,
    url: &str,
    dest: &PathBuf,
    control: Option<&DownloadControl>,
) -> Result<u64> {
    downloader.download_with(url, dest, control)
}

fn download_directory(
    spec: &ModelSpec,
    downloader: &dyn Downloader,
    dest: &PathBuf,
    control: Option<&DownloadControl>,
) -> Result<u64> {
    std::fs::create_dir_all(dest)?;
    let mut total = 0_u64;
    for file in &spec.files {
        if let Some(control) = control {
            control.check()?;
        }
        let path = dest.join(file);
        let size = match existing_size(&path) {
            Some(size) => size,
            None => downloader.download_with(&spec.file_url(file), &path, control)?,
        };
        if size == 0 {
            return Err(Error::msg(format!(
                "downloaded model file is empty: {file}"
            )));
        }
        total += size;
    }
    match spec.format {
        _ if split_gguf(spec) => {}
        ModelFormat::Vision => {
            let ggufs = spec
                .files
                .iter()
                .filter(|file| dest.join(file).exists())
                .count();
            if ggufs < spec.files.len() {
                return Err(Error::msg(format!(
                    "vision model directory is incomplete: {}",
                    dest.display()
                )));
            }
        }
        ModelFormat::Audio if crate::model_runtime::gguf_audio_dir(dest) => {}
        ModelFormat::Image if crate::model_runtime::mflux_dir(dest) => {}
        ModelFormat::Mlx | ModelFormat::Audio | ModelFormat::Image => {
            let has_weights = std::fs::read_dir(dest)?.flatten().any(|entry| {
                entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| name.ends_with(".safetensors"))
            });
            if !dest.join("config.json").exists() || !has_weights {
                return Err(Error::msg(format!(
                    "model directory is incomplete: {}",
                    dest.display()
                )));
            }
        }
        ModelFormat::Gguf => {
            return Err(Error::msg(format!("{} is not a directory model", spec.id)));
        }
        ModelFormat::Embedding => {
            let has_weights = dest.join("onnx").join("model.onnx").is_file()
                || dest.join("model.safetensors").is_file();
            let has_tokenizer = dest.join("tokenizer.json").is_file()
                || dest.join("sentencepiece.bpe.model").is_file();
            if !dest.join("config.json").is_file() || !has_weights || !has_tokenizer {
                return Err(Error::msg(format!(
                    "embedding model directory is incomplete: {}",
                    dest.display()
                )));
            }
        }
    }
    Ok(total)
}

fn existing_size(path: &PathBuf) -> Option<u64> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.is_file() && meta.len() > 0 {
        Some(meta.len())
    } else {
        None
    }
}

fn accept_size(size: u64, expected: u64) -> Result<()> {
    if size == 0 {
        return Err(Error::msg("downloaded model is empty"));
    }
    if expected > 0 && size != expected {
        // Hugging Face sizes can differ slightly by CDN metadata; accept a non-empty file
        // as long as it is not tiny compared with the catalog size.
        if size < expected / 2 {
            return Err(Error::msg(format!(
                "downloaded model is too small: {size} bytes"
            )));
        }
    }
    Ok(())
}

pub fn model_present(item: &InstalledModel) -> bool {
    if item.path.is_dir() {
        return std::fs::read_dir(&item.path)
            .map(|entries| entries.flatten().next().is_some())
            .unwrap_or(false);
    }
    item.path.is_file()
}

pub fn model_file(paths: &AppPaths, id: &str) -> Result<InstalledModel> {
    let model = load_installed(paths)?
        .into_iter()
        .find(|item| item.id == id)
        .ok_or_else(|| Error::msg(format!("model {id} is not installed")))?;
    if !model_present(&model) {
        return Err(Error::msg(format!(
            "model {id} file is missing; download the model again"
        )));
    }
    Ok(model)
}

pub fn register_installed_model(paths: &AppPaths, model: InstalledModel) -> Result<InstalledModel> {
    if !model_present(&model) {
        return Err(Error::msg(format!(
            "model {} is not present at {}",
            model.id,
            model.path.display()
        )));
    }
    let mut all = load_installed(paths)?;
    all.retain(|item| item.id != model.id);
    all.push(model.clone());
    save_installed(paths, &all)?;
    Ok(model)
}

pub fn delete_installed_model(paths: &AppPaths, id: &str) -> Result<()> {
    let mut installed = load_installed(paths)?;
    let Some(index) = installed.iter().position(|item| item.id == id) else {
        return Err(Error::msg(format!("model {id} is not installed")));
    };
    let model = installed.remove(index);
    let models_dir = paths.models_dir();
    if model.path.starts_with(&models_dir) {
        let shard_dir = model
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| crate::download_options::shard_of(name).is_some())
            .and_then(|_| model.path.parent())
            .filter(|dir| {
                model.id.starts_with("hf:") && dir.parent() == Some(models_dir.as_path())
            });
        if let Some(dir) = shard_dir {
            let _ = std::fs::remove_dir_all(dir);
        } else if model.path.is_dir() {
            let _ = std::fs::remove_dir_all(&model.path);
        } else {
            let _ = std::fs::remove_file(&model.path);
            discard_partial(&model.path);
            let _ = std::fs::remove_dir_all(crate::model_runtime::projector_dir(&model.path));
        }
    }
    save_installed(paths, &installed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{MLX_SMOKE_MODEL_ID, SMOKE_MODEL_ID};
    use std::collections::HashMap;
    use tempfile::tempdir;

    struct FakeDownloader {
        files: HashMap<String, Vec<u8>>,
    }

    impl Downloader for FakeDownloader {
        fn download(&self, url: &str, dest: &std::path::Path) -> Result<u64> {
            let bytes = self
                .files
                .get(url)
                .cloned()
                .ok_or_else(|| Error::msg("missing fixture"))?;
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(dest, &bytes)?;
            Ok(bytes.len() as u64)
        }
    }

    #[test]
    fn downloads_and_lists_smoke_model() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let spec = model_by_id(SMOKE_MODEL_ID).unwrap();
        let payload = vec![7_u8; (spec.size_bytes / 2) as usize + 8];
        let downloader = FakeDownloader {
            files: HashMap::from([(spec.url.clone(), payload.clone())]),
        };
        assert!(list_models(&paths).unwrap()[0].installed == false);
        let installed = download_model(&paths, &downloader, SMOKE_MODEL_ID).unwrap();
        assert_eq!(installed.size_bytes, payload.len() as u64);
        assert!(list_models(&paths).unwrap()[0].installed);
        assert_eq!(
            model_file(&paths, SMOKE_MODEL_ID).unwrap().path,
            installed.path
        );
        assert!(model_file(&paths, "missing").is_err());
    }

    #[test]
    fn rejects_empty_or_tiny_downloads() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let spec = model_by_id(SMOKE_MODEL_ID).unwrap();
        let empty = FakeDownloader {
            files: HashMap::from([(spec.url.clone(), Vec::new())]),
        };
        assert!(download_model(&paths, &empty, SMOKE_MODEL_ID).is_err());
        let tiny = FakeDownloader {
            files: HashMap::from([(spec.url.clone(), vec![1, 2, 3])]),
        };
        assert!(download_model(&paths, &tiny, SMOKE_MODEL_ID).is_err());
        assert!(download_model(&paths, &tiny, "nope").is_err());
        let exact = FakeDownloader {
            files: HashMap::from([(spec.url.clone(), vec![3_u8; spec.size_bytes as usize])]),
        };
        let installed = download_model(&paths, &exact, SMOKE_MODEL_ID).unwrap();
        assert_eq!(installed.size_bytes, spec.size_bytes);
        let again = download_model(&paths, &exact, SMOKE_MODEL_ID).unwrap();
        assert_eq!(again.id, SMOKE_MODEL_ID);
    }

    #[test]
    fn downloads_mlx_directory_model() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let spec = model_by_id(MLX_SMOKE_MODEL_ID).unwrap();
        let mut files = HashMap::new();
        let payload_size = (spec.size_bytes / 2) as usize + 16;
        for file in &spec.files {
            let bytes = if file == "model.safetensors" {
                vec![9_u8; payload_size]
            } else {
                b"{}".to_vec()
            };
            files.insert(spec.file_url(file), bytes);
        }
        let downloader = FakeDownloader { files };
        let installed = download_model(&paths, &downloader, MLX_SMOKE_MODEL_ID).unwrap();
        assert!(installed.path.is_dir());
        assert!(installed.path.join("config.json").exists());
        assert!(installed.path.join("model.safetensors").exists());
        assert_eq!(installed.format, crate::catalog::ModelFormat::Mlx);
        assert!(list_models(&paths)
            .unwrap()
            .iter()
            .any(|item| item.spec.id == MLX_SMOKE_MODEL_ID && item.installed));
    }

    #[test]
    fn rejects_incomplete_or_empty_mlx_directory() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let spec = model_by_id(MLX_SMOKE_MODEL_ID).unwrap();
        let mut files = HashMap::new();
        for file in &spec.files {
            files.insert(
                spec.file_url(file),
                if file == "config.json" {
                    Vec::new()
                } else {
                    vec![1_u8; 8]
                },
            );
        }
        let empty = FakeDownloader { files };
        assert!(download_model(&paths, &empty, MLX_SMOKE_MODEL_ID).is_err());

        let mut tiny_files = HashMap::new();
        for file in &spec.files {
            tiny_files.insert(spec.file_url(file), vec![1_u8; 4]);
        }
        let tiny = FakeDownloader { files: tiny_files };
        assert!(download_model(&paths, &tiny, MLX_SMOKE_MODEL_ID).is_err());

        let missing = FakeDownloader {
            files: HashMap::new(),
        };
        assert!(download_model(&paths, &missing, MLX_SMOKE_MODEL_ID).is_err());
    }

    #[test]
    fn lists_downloaded_models_outside_the_catalog() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let extra = InstalledModel {
            id: "hf:gguf:example/tiny:tiny.gguf".into(),
            name: "tiny".into(),
            format: ModelFormat::Gguf,
            path: paths.model_path("tiny.gguf"),
            size_bytes: 12,
        };
        save_installed(&paths, &[extra.clone()]).unwrap();
        let listed = list_models(&paths).unwrap();
        let missing = listed.iter().find(|item| item.spec.id == extra.id).unwrap();
        assert!(!missing.installed);
        assert!(missing.missing);
        std::fs::create_dir_all(extra.path.parent().unwrap()).unwrap();
        std::fs::write(&extra.path, b"tiny-weights").unwrap();
        let listed = list_models(&paths).unwrap();
        assert!(listed
            .iter()
            .any(|item| item.spec.id.starts_with("hf:gguf:") && item.installed && !item.missing));
        assert_eq!(list_installed_models(&paths).unwrap().len(), 1);
        delete_installed_model(&paths, &extra.id).unwrap();
        assert!(!extra.path.exists());
        assert!(list_installed_models(&paths).unwrap().is_empty());
        assert!(delete_installed_model(&paths, &extra.id).is_err());

        let outside = dir.path().join("kept-qwen4");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(
            outside.join("config.json"),
            br#"{"model_type":"qwen4_moe"}"#,
        )
        .unwrap();
        std::fs::write(outside.join("model.safetensors"), b"weights").unwrap();
        let registered = register_installed_model(
            &paths,
            InstalledModel {
                id: "local:mlx:qwen4".into(),
                name: "Qwen4".into(),
                format: ModelFormat::Mlx,
                path: outside.clone(),
                size_bytes: 7,
            },
        )
        .unwrap();
        assert_eq!(registered.path, outside);
        delete_installed_model(&paths, "local:mlx:qwen4").unwrap();
        assert!(outside.join("config.json").is_file());
        assert!(list_installed_models(&paths).unwrap().is_empty());
    }

    #[test]
    fn reuses_existing_downloads_and_vision_directories() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let spec = model_by_id(crate::catalog::IMAGE_MODEL_ID).unwrap();
        let payload = vec![4_u8; (spec.size_bytes / 2) as usize + 8];
        std::fs::write(paths.model_path(&spec.filename), &payload).unwrap();
        let empty = FakeDownloader {
            files: HashMap::new(),
        };
        let installed = download_model(&paths, &empty, crate::catalog::IMAGE_MODEL_ID).unwrap();
        assert_eq!(installed.size_bytes, payload.len() as u64);

        let vision = model_by_id(crate::catalog::VISION_MODEL_ID).unwrap();
        let mut files = HashMap::new();
        let vision_payload = (vision.size_bytes / 2) as usize + 8;
        for (index, file) in vision.files.iter().enumerate() {
            let bytes = if index == 0 {
                vec![5_u8; vision_payload]
            } else {
                vec![6_u8; 32]
            };
            files.insert(vision.file_url(file), bytes);
        }
        let downloader = FakeDownloader { files };
        let vision_installed =
            download_model(&paths, &downloader, crate::catalog::VISION_MODEL_ID).unwrap();
        assert!(vision_installed.path.is_dir());
        let again = download_model(&paths, &empty, crate::catalog::VISION_MODEL_ID).unwrap();
        assert_eq!(again.id, crate::catalog::VISION_MODEL_ID);

        let audio = model_by_id(crate::catalog::AUDIO_MODEL_ID).unwrap();
        let mut audio_files = HashMap::new();
        let audio_payload = (audio.size_bytes / 2) as usize + 8;
        for file in &audio.files {
            let bytes = if file.ends_with("kokoro-v1_0.safetensors") {
                vec![7_u8; audio_payload]
            } else {
                b"{}".to_vec()
            };
            audio_files.insert(audio.file_url(file), bytes);
        }
        let audio_installed = download_model(
            &paths,
            &FakeDownloader { files: audio_files },
            crate::catalog::AUDIO_MODEL_ID,
        )
        .unwrap();
        assert!(audio_installed
            .path
            .join("voices/af_heart.safetensors")
            .exists());

        let incomplete = FakeDownloader {
            files: HashMap::from([(vision.file_url(&vision.files[0]), vec![1_u8; 8])]),
        };
        let other = tempdir().unwrap();
        let other_paths = AppPaths::from_home(other.path());
        assert!(
            download_model(&other_paths, &incomplete, crate::catalog::VISION_MODEL_ID).is_err()
        );
    }

    #[test]
    fn download_rejects_a_ple_table() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&3_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u64.to_le_bytes());
        bytes.extend_from_slice(&1_u64.to_le_bytes());
        let key = b"general.architecture";
        bytes.extend_from_slice(&(key.len() as u64).to_le_bytes());
        bytes.extend_from_slice(key);
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        let architecture = b"strata-ple";
        bytes.extend_from_slice(&(architecture.len() as u64).to_le_bytes());
        bytes.extend_from_slice(architecture);
        let spec = crate::catalog::ModelSpec {
            id: "hf:gguf:example/ple:table.gguf".into(),
            name: "PLE".into(),
            format: crate::catalog::ModelFormat::Gguf,
            url: "https://example.test/ple.gguf".into(),
            filename: "example--ple-table.gguf".into(),
            files: Vec::new(),
            size_bytes: bytes.len() as u64,
            smoke: false,
        };
        let downloader = FakeDownloader {
            files: HashMap::from([(spec.url.clone(), bytes)]),
        };
        let err = download_spec(&paths, &downloader, &spec).unwrap_err();
        assert!(err.to_string().contains("PLE table"));
        assert!(load_installed(&paths).unwrap().is_empty());
    }

    #[test]
    fn installs_mock_models_without_network() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let empty = FakeDownloader {
            files: HashMap::new(),
        };
        let chat = download_model(&paths, &empty, crate::catalog::MOCK_CHAT_MODEL_ID).unwrap();
        assert_eq!(chat.id, crate::catalog::MOCK_CHAT_MODEL_ID);
        assert!(chat.path.is_file());
        let image = download_model(&paths, &empty, crate::catalog::MOCK_IMAGE_MODEL_ID).unwrap();
        assert!(image.path.is_file());
        let audio = download_model(&paths, &empty, crate::catalog::MOCK_AUDIO_MODEL_ID).unwrap();
        assert!(audio.path.is_dir());
    }
}

use std::path::{Path, PathBuf};

use crate::catalog::{ModelFormat, ModelSpec};
use crate::error::{Error, Result};
use crate::fetch::Downloader;
use crate::models::{download_spec, register_installed_model, InstalledModel};
use crate::paths::AppPaths;

/// Splits a Hugging Face page or file link into its repository and optional file.
pub fn hub_link(url: &str) -> Option<(String, Option<String>)> {
    let rest = url
        .strip_prefix("https://huggingface.co/")
        .or_else(|| url.strip_prefix("https://hf.co/"))?;
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let parts: Vec<&str> = rest.split('/').filter(|part| !part.is_empty()).collect();
    if parts.len() < 2 {
        return None;
    }
    let repo = format!("{}/{}", parts[0], parts[1]);
    let file = match parts.get(2) {
        Some(&"blob") | Some(&"resolve") if parts.len() > 4 => {
            Some(parts[4..].join("/").replace("%20", " "))
        }
        _ => None,
    };
    Some((repo, file))
}

fn safe(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

pub fn download_link(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    url: &str,
    format: Option<ModelFormat>,
) -> Result<InstalledModel> {
    let url = url.trim();
    if !url.starts_with("https://") {
        return Err(Error::msg("a model link must start with https://"));
    }
    if let Some((repo, file)) = hub_link(url) {
        return crate::hub::download_hub_model(paths, downloader, &repo, file.as_deref());
    }
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or("");
    let format = match format {
        Some(format) => format,
        None if name.to_ascii_lowercase().ends_with(".gguf") => ModelFormat::Gguf,
        None => return Err(Error::msg("this model link needs a format")),
    };
    if name.is_empty() || name.contains("..") {
        return Err(Error::msg("this model link has no file name"));
    }
    let filename = safe(&format!("link-{name}"));
    download_spec(
        paths,
        downloader,
        &ModelSpec {
            id: format!("link:{filename}"),
            name: name.to_string(),
            format,
            url: url.to_string(),
            filename,
            files: Vec::new(),
            size_bytes: 0,
            smoke: false,
        },
    )
}

/// Registers a model that is already on this machine. The file stays where it is.
pub fn import_local(
    paths: &AppPaths,
    path: &str,
    format: Option<ModelFormat>,
) -> Result<InstalledModel> {
    let source = PathBuf::from(path.trim());
    if !source.is_absolute() || !source.exists() {
        return Err(Error::NotFound(source));
    }
    let name = source
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("model")
        .to_string();
    let format = match format {
        Some(format) => format,
        None if name.to_ascii_lowercase().ends_with(".gguf") => ModelFormat::Gguf,
        None if source.join("config.json").is_file() => ModelFormat::Mlx,
        None if crate::model_runtime::gguf_audio_dir(&source) => ModelFormat::Audio,
        None if crate::model_runtime::mflux_dir(&source) => ModelFormat::Image,
        None => return Err(Error::msg("this local model needs a format")),
    };
    if format == ModelFormat::Gguf {
        crate::context_limit::reject_companion_gguf(&source)?;
    }
    let nested = ["transformer", "vae", "text_encoder", "speech_tokenizer"]
        .iter()
        .map(|part| source.join(part))
        .filter(|part| part.is_dir())
        .map(|part| size_of(&part))
        .sum::<u64>();
    let size_bytes = size_of(&source) + nested;
    register_installed_model(
        paths,
        InstalledModel {
            id: format!("local:{}", safe(&name)),
            name,
            format,
            path: source,
            size_bytes,
        },
    )
}

fn size_of(path: &Path) -> u64 {
    if path.is_dir() {
        return std::fs::read_dir(path)
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|entry| entry.metadata().ok())
                    .filter(|meta| meta.is_file())
                    .map(|meta| meta.len())
                    .sum()
            })
            .unwrap_or(0);
    }
    std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn dir_for_mflux(paths: &AppPaths) -> PathBuf {
        let dir = paths.home.join("flux2-klein");
        crate::model_runtime::tests::mflux_folder(&dir);
        dir
    }

    struct Down;
    impl Downloader for Down {
        fn download(&self, _url: &str, dest: &Path) -> Result<u64> {
            std::fs::write(dest, b"GGUF")?;
            Ok(4)
        }
    }

    #[test]
    fn reads_hub_links() {
        assert_eq!(
            hub_link("https://huggingface.co/a/b/blob/main/Q4/x.gguf?download=true"),
            Some(("a/b".into(), Some("Q4/x.gguf".into())))
        );
        assert_eq!(hub_link("https://hf.co/a/b"), Some(("a/b".into(), None)));
        assert_eq!(hub_link("https://huggingface.co/a"), None);
        assert_eq!(hub_link("https://example.com/a/b"), None);
    }

    #[test]
    fn downloads_direct_links() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let model = download_link(&paths, &Down, "https://example.com/m/x.gguf", None).unwrap();
        assert_eq!(model.format, ModelFormat::Gguf);
        let image = download_link(
            &paths,
            &Down,
            "https://example.com/m/x.safetensors",
            Some(ModelFormat::Image),
        )
        .unwrap();
        assert_eq!(image.format, ModelFormat::Image);
        assert!(download_link(&paths, &Down, "http://example.com/x.gguf", None).is_err());
        assert!(download_link(&paths, &Down, "https://example.com/x.bin", None).is_err());
        assert!(download_link(
            &paths,
            &Down,
            "https://example.com/",
            Some(ModelFormat::Gguf)
        )
        .is_err());
        assert!(download_link(&paths, &Down, "https://huggingface.co/a/b", None).is_err());
    }

    #[test]
    fn imports_local_models() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path().join("home"));
        let gguf = dir.path().join("local.gguf");
        std::fs::write(&gguf, b"GGUF").unwrap();
        let model = import_local(&paths, gguf.to_str().unwrap(), None).unwrap();
        assert_eq!(model.size_bytes, 4);
        let folder = dir.path().join("mlx");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("config.json"), b"{}").unwrap();
        let mlx = import_local(&paths, folder.to_str().unwrap(), None).unwrap();
        assert_eq!(mlx.format, ModelFormat::Mlx);
        assert_eq!(mlx.size_bytes, 2);
        let other = dir.path().join("img.bin");
        std::fs::write(&other, b"x").unwrap();
        assert!(import_local(&paths, other.to_str().unwrap(), None).is_err());
        assert!(import_local(&paths, other.to_str().unwrap(), Some(ModelFormat::Image)).is_ok());
        let flux = dir_for_mflux(&paths);
        assert_eq!(
            import_local(&paths, flux.to_str().unwrap(), None)
                .unwrap()
                .format,
            ModelFormat::Image
        );
        let speech = paths.home.join("speech-gguf");
        std::fs::create_dir_all(&speech).unwrap();
        std::fs::write(speech.join("voice.gguf"), b"GGUF").unwrap();
        std::fs::write(speech.join("mmproj-voice.gguf"), b"GGUF").unwrap();
        assert_eq!(
            import_local(&paths, speech.to_str().unwrap(), None)
                .unwrap()
                .format,
            ModelFormat::Audio
        );
        assert!(import_local(&paths, "relative.gguf", None).is_err());
    }
}

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

const DATA_DIR: &str = "storyloom";
const DB_FILE: &str = "storyloom.sqlite";

// Names used before the app was renamed. Installed runners and models store absolute paths,
// so an existing folder is used where it is instead of being moved.
const LEGACY_DATA_DIRS: [&str; 2] = ["drph", "drpai"];
const LEGACY_DB_FILES: [&str; 2] = ["drph.sqlite", "drpai.sqlite"];

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub home: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Result<Self> {
        if let Ok(override_home) =
            std::env::var("STORYLOOM_HOME").or_else(|_| std::env::var("DRPH_HOME"))
        {
            if !override_home.trim().is_empty() {
                return Ok(Self {
                    home: PathBuf::from(override_home),
                });
            }
        }
        let data = dirs::data_dir()
            .ok_or_else(|| Error::msg("could not resolve the local data directory"))?;
        Ok(Self::in_data_dir(&data))
    }

    fn in_data_dir(data: &Path) -> Self {
        let home = data.join(DATA_DIR);
        if !home.exists() {
            if let Some(home) = LEGACY_DATA_DIRS
                .iter()
                .map(|name| data.join(name))
                .find(|path| path.is_dir())
            {
                return Self { home };
            }
        }
        Self { home }
    }

    pub fn from_home(home: impl Into<PathBuf>) -> Self {
        Self { home: home.into() }
    }

    pub fn runners_dir(&self) -> PathBuf {
        self.home.join("runners")
    }

    pub fn models_dir(&self) -> PathBuf {
        self.home.join("models")
    }

    pub fn downloads_dir(&self) -> PathBuf {
        self.home.join("downloads")
    }

    pub fn outputs_dir(&self) -> PathBuf {
        self.home.join("outputs")
    }

    pub fn generated_images_dir(&self) -> PathBuf {
        self.home.join("generated-images")
    }

    pub fn attachments_dir(&self) -> PathBuf {
        self.home.join("attachments")
    }

    pub fn avatars_dir(&self) -> PathBuf {
        self.home.join("avatars")
    }

    pub fn profiles_path(&self) -> PathBuf {
        self.home.join("profiles.json")
    }

    pub fn setups_path(&self) -> PathBuf {
        self.home.join("model-setups.json")
    }

    pub fn chats_path(&self) -> PathBuf {
        self.home.join("chats.json")
    }

    pub fn db_path(&self) -> PathBuf {
        let path = self.home.join(DB_FILE);
        if !path.exists() {
            if let Some(legacy) = LEGACY_DB_FILES
                .iter()
                .map(|name| self.home.join(name))
                .find(|path| path.is_file())
            {
                return legacy;
            }
        }
        path
    }

    pub fn speech_dir(&self) -> PathBuf {
        self.runners_dir().join("speech")
    }

    pub fn settings_path(&self) -> PathBuf {
        self.home.join("settings.json")
    }

    pub fn installed_runners_path(&self) -> PathBuf {
        self.home.join("installed-runners.json")
    }

    pub fn installed_models_path(&self) -> PathBuf {
        self.home.join("installed-models.json")
    }

    pub fn recommendations_cache_path(&self) -> PathBuf {
        self.home.join("recommendations-cache.json")
    }

    pub fn search_cache_path(&self) -> PathBuf {
        self.home.join("search-cache.json")
    }

    pub fn runner_dir(&self, id: &str, version: &str) -> PathBuf {
        self.runners_dir().join(id).join(version)
    }

    pub fn model_path(&self, filename: &str) -> PathBuf {
        self.models_dir().join(filename)
    }

    pub fn generate_stop_path(&self) -> PathBuf {
        self.home.join("generate.stop")
    }

    pub fn ensure_layout(&self) -> Result<()> {
        for dir in [
            self.home.clone(),
            self.runners_dir(),
            self.models_dir(),
            self.downloads_dir(),
            self.outputs_dir(),
            self.attachments_dir(),
            self.avatars_dir(),
        ] {
            std::fs::create_dir_all(&dir)?;
        }
        Ok(())
    }
}

pub fn is_within(base: &Path, candidate: &Path) -> bool {
    let base = dunce_canonicalize(base);
    let candidate = dunce_canonicalize(candidate);
    candidate.starts_with(base)
}

fn dunce_canonicalize(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Replaces a file in one step so a reader on another thread never sees half of it.
pub(crate) fn write_replacing(
    path: &std::path::Path,
    contents: impl AsRef<[u8]>,
) -> std::io::Result<()> {
    static WRITES: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = WRITES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut partial = path.as_os_str().to_owned();
    partial.push(format!(".{}.partial", std::process::id()));
    let partial = std::path::PathBuf::from(partial);
    std::fs::write(&partial, contents)?;
    std::fs::rename(&partial, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&partial);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn builds_local_layout_under_home() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        assert!(paths.runners_dir().is_dir());
        assert!(paths.models_dir().is_dir());
        assert!(paths.downloads_dir().is_dir());
        assert!(paths.outputs_dir().is_dir());
        assert!(paths.attachments_dir().is_dir());
        assert!(paths.avatars_dir().is_dir());
        assert_eq!(paths.profiles_path(), dir.path().join("profiles.json"));
        assert_eq!(paths.setups_path(), dir.path().join("model-setups.json"));
        assert_eq!(
            paths.recommendations_cache_path(),
            dir.path().join("recommendations-cache.json")
        );
        assert_eq!(paths.chats_path(), dir.path().join("chats.json"));
        assert_eq!(paths.db_path(), dir.path().join("storyloom.sqlite"));
        assert_eq!(paths.speech_dir(), dir.path().join("runners/speech"));
        assert_eq!(
            paths.runner_dir("llama.cpp", "b1"),
            dir.path().join("runners/llama.cpp/b1")
        );
        assert_eq!(paths.model_path("a.gguf"), dir.path().join("models/a.gguf"));
        assert_eq!(paths.generate_stop_path(), dir.path().join("generate.stop"));
        assert!(is_within(dir.path(), &paths.models_dir()));
    }

    #[test]
    fn keeps_using_data_saved_under_the_old_name() {
        let data = tempdir().unwrap();
        assert_eq!(
            AppPaths::in_data_dir(data.path()).home,
            data.path().join("storyloom")
        );

        let legacy = data.path().join("drpai");
        std::fs::create_dir(&legacy).unwrap();
        let paths = AppPaths::in_data_dir(data.path());
        assert_eq!(paths.home, legacy);
        assert_eq!(paths.db_path(), legacy.join("storyloom.sqlite"));
        std::fs::write(legacy.join("drpai.sqlite"), "").unwrap();
        assert_eq!(paths.db_path(), legacy.join("drpai.sqlite"));
        std::fs::write(legacy.join("storyloom.sqlite"), "").unwrap();
        assert_eq!(paths.db_path(), legacy.join("storyloom.sqlite"));

        let previous = data.path().join("drph");
        std::fs::create_dir(&previous).unwrap();
        std::fs::write(previous.join("drph.sqlite"), "").unwrap();
        let paths = AppPaths::in_data_dir(data.path());
        assert_eq!(paths.home, previous);
        assert_eq!(paths.db_path(), previous.join("drph.sqlite"));

        std::fs::create_dir(data.path().join("storyloom")).unwrap();
        assert_eq!(
            AppPaths::in_data_dir(data.path()).home,
            data.path().join("storyloom")
        );
    }

    #[test]
    fn resolve_honors_override_and_default() {
        let dir = tempdir().unwrap();
        std::env::set_var("STORYLOOM_HOME", dir.path());
        let overridden = AppPaths::resolve().unwrap();
        std::env::remove_var("STORYLOOM_HOME");
        assert_eq!(overridden.home, dir.path());
        let fallback = AppPaths::resolve().unwrap();
        assert!(
            fallback.home.ends_with(DATA_DIR)
                || LEGACY_DATA_DIRS
                    .iter()
                    .any(|name| fallback.home.ends_with(name))
        );
        assert!(!is_within(dir.path(), std::path::Path::new("/")));
    }
}

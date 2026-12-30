//! The web page that describes a model on the site it comes from.

use super::{load, media, PRESETS};
use crate::paths::AppPaths;

/// Encodes each part of a model id for use in a web address.
fn path(id: &str) -> String {
    let mut out = String::new();
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn hub(repo: &str) -> String {
    let repo = repo.trim().trim_matches('/');
    if repo.is_empty() {
        String::new()
    } else {
        format!("https://huggingface.co/{}", path(repo))
    }
}

/// OpenAI documents a model family once, without its dated snapshot.
fn openai(model: &str) -> String {
    let model = model
        .strip_prefix("ft:")
        .map_or(model, |rest| rest.split(':').next().unwrap_or(rest));
    let mut parts: Vec<&str> = model.split('-').collect();
    let digits = |part: &str, len: usize| {
        part.len() == len && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    let n = parts.len();
    if n > 3 && digits(parts[n - 3], 4) && digits(parts[n - 2], 2) && digits(parts[n - 1], 2) {
        parts.truncate(n - 3);
    } else if n > 1 && digits(parts[n - 1], 4) {
        parts.truncate(n - 1);
    }
    format!(
        "https://developers.openai.com/api/docs/models/{}",
        path(&parts.join("-"))
    )
}

fn claude(model: &str) -> String {
    let lower = model.to_lowercase();
    let Some(rest) = lower.strip_prefix("claude-") else {
        return "https://platform.claude.com/docs/en/models/overview".into();
    };
    let parts: Vec<&str> = rest
        .split(['-', '.'])
        .take_while(|part| part.len() < 8)
        .collect();
    format!(
        "https://platform.claude.com/docs/en/models/{}/overview",
        path(&parts.join("-"))
    )
}

fn known(provider: &str, model: &str, kind: &str) -> Option<String> {
    Some(match provider {
        "openai" | "codex" => openai(model),
        "openrouter" => format!("https://openrouter.ai/{}", path(model)),
        "groq" => format!("https://console.groq.com/docs/model/{}", path(model)),
        "together" => format!("https://api.together.ai/playground/models/{}", path(model)),
        "venice" if kind == "embedding" => "https://docs.venice.ai/models/embeddings".into(),
        "venice" => format!(
            "https://venice.ai/models/{}",
            path(&model.to_lowercase().replace('.', "-"))
        ),
        "nanogpt" => {
            let section = match kind {
                "image_generation" => "image",
                "audio" => "audio",
                "embedding" => "embeddings",
                _ => "text",
            };
            if kind == "guard" && media::moderates(&format!("api:nanogpt:{model}")) {
                "https://docs.nano-gpt.com/api-reference/endpoint/moderation-models".into()
            } else {
                format!("https://nano-gpt.com/models/{section}/{}", path(model))
            }
        }
        "huggingface" => hub(model.split(':').next().unwrap_or(model)),
        "claude" => claude(model),
        "grok" => format!("https://docs.grok.com/developers/models/{}", path(model)),
        _ => return None,
    })
}

/// Finds the model pages of one provider.
pub struct Pages {
    provider: String,
    site: String,
}

impl Pages {
    pub fn of(paths: &AppPaths, provider: &str) -> Self {
        if provider != "custom" {
            return Self {
                provider: provider.into(),
                site: String::new(),
            };
        }
        let base = load(paths)
            .ok()
            .and_then(|mut store| store.connections.remove("custom"))
            .map(|saved| saved.base_url)
            .unwrap_or_default();
        let host = |url: &str| {
            reqwest::Url::parse(url)
                .ok()
                .and_then(|url| url.host_str().map(str::to_string))
        };
        let own = host(&base);
        let same = PRESETS
            .iter()
            .find(|item| own.is_some() && host(item.base_url) == own);
        let site = reqwest::Url::parse(&base)
            .map(|url| url.origin().ascii_serialization())
            .unwrap_or_default();
        Self {
            provider: same.map_or("custom", |item| item.id).into(),
            site,
        }
    }

    pub fn page(&self, model: &str, kind: &str) -> String {
        known(&self.provider, model, kind).unwrap_or_else(|| self.site.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::{save_connection, Connection};

    #[test]
    fn links_each_provider_to_its_own_pages() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let page =
            |provider: &str, model: &str, kind: &str| Pages::of(&paths, provider).page(model, kind);
        assert_eq!(
            page(
                "openrouter",
                "cognitivecomputations/dolphin-mistral-24b-venice-edition",
                "conversation"
            ),
            "https://openrouter.ai/cognitivecomputations/dolphin-mistral-24b-venice-edition"
        );
        assert_eq!(
            page("openrouter", "a/b:free", ""),
            "https://openrouter.ai/a/b%3Afree"
        );
        assert!(page("openai", "gpt-4o-2024-08-06", "").ends_with("/models/gpt-4o"));
        assert!(page("openai", "ft:gpt-4o:org::id", "").ends_with("/models/gpt-4o"));
        assert!(page("codex", "gpt-4-0613", "").ends_with("/models/gpt-4"));
        assert!(page("groq", "openai/gpt-oss-20b", "").ends_with("/docs/model/openai/gpt-oss-20b"));
        assert!(page("together", "hexgrad/Kokoro-82M", "audio")
            .ends_with("/playground/models/hexgrad/Kokoro-82M"));
        assert!(page("venice", "deepseek-v3.2", "").ends_with("/models/deepseek-v3-2"));
        assert!(page("venice", "x", "embedding").ends_with("/models/embeddings"));
        assert!(page("nanogpt", "a/b", "image_generation").contains("/models/image/a/b"));
        assert!(page("nanogpt", "a", "audio").contains("/models/audio/a"));
        assert!(page("nanogpt", "a", "embedding").contains("/models/embeddings/a"));
        assert!(page("nanogpt", "openai/gpt-oss-safeguard-20b", "guard").contains("/models/text/"));
        assert!(page("nanogpt", "omni-moderation-latest", "guard").ends_with("moderation-models"));
        assert_eq!(
            page("huggingface", "a/b:fastest", ""),
            "https://huggingface.co/a/b"
        );
        assert!(
            page("claude", "claude-haiku-4-5-20251001", "").ends_with("/models/haiku-4-5/overview")
        );
        assert!(page("claude", "default", "").ends_with("/models/overview"));
        assert!(page("grok", "grok-4.7", "").ends_with("/models/grok-4.7"));
        assert_eq!(hub(""), "");
        assert_eq!(page("custom", "a", ""), "");
        let custom = |base: &str| {
            save_connection(
                &paths,
                "custom",
                Connection {
                    method: "none".into(),
                    base_url: base.into(),
                    ..Connection::default()
                },
            )
            .unwrap()
        };
        custom("http://localhost:1234/v1");
        assert_eq!(page("custom", "a", ""), "http://localhost:1234");
        custom("https://openrouter.ai/api/v1");
        assert_eq!(page("custom", "a/b", ""), "https://openrouter.ai/a/b");
    }
}

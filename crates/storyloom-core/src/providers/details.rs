//! What a provider's model list says about a model beyond its name.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{count, has, text};

const DESCRIPTION_LIMIT: usize = 1_200;
const LIST_LIMIT: usize = 12;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Details {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub created: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub updated: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub license: String,
    /// The Hugging Face repository of the model's weights.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub repo: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub format: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub quantization: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub knowledge_cutoff: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub retires: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub size_bytes: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub parameters: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub downloads: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub likes: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub max_output: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub dimensions: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub voices: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub resolutions: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hosts: Vec<String>,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

fn first(item: &Value, paths: &[&str]) -> String {
    paths
        .iter()
        .map(|path| text(item, path).trim())
        .find(|value| !value.is_empty())
        .unwrap_or_default()
        .to_string()
}

fn number(item: &Value, paths: &[&str]) -> u64 {
    paths
        .iter()
        .find_map(|path| count(item, path))
        .map_or(0, u64::from)
}

fn wide(item: &Value, path: &str) -> u64 {
    item.pointer(path).and_then(Value::as_u64).unwrap_or(0)
}

fn list<'a>(item: &'a Value, paths: &[&str]) -> &'a [Value] {
    paths
        .iter()
        .filter_map(|path| {
            let found = item.pointer(path)?;
            found.get("values").unwrap_or(found).as_array()
        })
        .find(|items| !items.is_empty())
        .map_or(&[], Vec::as_slice)
}

fn names(item: &Value, paths: &[&str]) -> Vec<String> {
    list(item, paths)
        .iter()
        .filter_map(|entry| entry.as_str().or_else(|| entry.get("type")?.as_str()))
        .take(LIST_LIMIT)
        .map(str::to_string)
        .collect()
}

fn date(item: &Value, paths: &[&str]) -> String {
    paths
        .iter()
        .filter_map(|path| item.pointer(path))
        .find_map(|value| match value {
            Value::Number(seconds) => seconds
                .as_u64()
                .filter(|seconds| *seconds > 0 && *seconds < 10_000_000_000)
                .map(super::wallet::iso_time),
            Value::String(text) if !text.trim().is_empty() => Some(text.trim().to_string()),
            _ => None,
        })
        .unwrap_or_default()
}

fn repo(value: &str) -> String {
    let path = value
        .trim()
        .trim_start_matches("https://huggingface.co/")
        .trim_matches('/');
    let parts: Vec<&str> = path.split('/').collect();
    let plain = |part: &&str| {
        !part.is_empty()
            && !part.contains("..")
            && part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
    };
    if parts.len() == 2 && parts.iter().all(plain) {
        path.to_string()
    } else {
        String::new()
    }
}

fn on(item: &Value, paths: &[&str]) -> bool {
    paths
        .iter()
        .any(|path| item.pointer(path).and_then(Value::as_bool) == Some(true))
}

impl Details {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Reads the details an API provider or command-line tool lists for one model.
    pub(crate) fn listed(provider: &str, id: &str, item: &Value) -> Self {
        let mut description = first(item, &["/description", "/model_spec/description"]);
        if description.chars().count() > DESCRIPTION_LIMIT {
            description = description.chars().take(DESCRIPTION_LIMIT).collect();
            description.push('…');
        }
        let mut author = first(item, &["/organization", "/author", "/owned_by"]);
        if author == provider || author.starts_with(&format!("{provider}.")) || author == "system" {
            author.clear();
        }
        let mut weights = repo(&first(
            item,
            &[
                "/hugging_face_id",
                "/huggingface_id",
                "/model_spec/modelSource",
            ],
        ));
        if weights.is_empty() && provider == "huggingface" {
            weights = repo(id.split(':').next().unwrap_or(id));
        }
        let mut quantization = first(
            item,
            &["/quantization", "/model_spec/capabilities/quantization"],
        );
        if quantization == "not-available" {
            quantization.clear();
        }
        let hosts = list(item, &["/providers"]);
        let live: Vec<&Value> = hosts
            .iter()
            .filter(|host| matches!(text(host, "/status"), "" | "live"))
            .collect();
        let supports = |name: &str, flag: &str| {
            has(item, "/supported_parameters", name) == Some(true)
                || live.iter().any(|host| on(host, &[flag]))
        };
        let mut capabilities = Vec::new();
        if supports("reasoning", "/supports_reasoning")
            || item.get("reasoning").is_some_and(Value::is_object)
            || on(
                item,
                &[
                    "/capabilities/reasoning",
                    "/model_spec/capabilities/supportsReasoning",
                ],
            )
        {
            capabilities.push("reasoning".to_string());
        }
        if supports("tools", "/supports_tools")
            || on(
                item,
                &[
                    "/capabilities/tool_calling",
                    "/model_spec/capabilities/supportsFunctionCalling",
                ],
            )
        {
            capabilities.push("tools".to_string());
        }
        let max_output = number(
            item,
            &[
                "/top_provider/max_completion_tokens",
                "/max_completion_tokens",
                "/max_output_tokens",
                "/model_spec/maxCompletionTokens",
            ],
        )
        .max(
            live.iter()
                .map(|host| number(host, &["/max_completion_tokens"]))
                .max()
                .unwrap_or(0),
        );
        Self {
            description,
            author,
            created: date(item, &["/created", "/createdAt", "/created_at"]),
            updated: date(item, &["/lastModified", "/updated_at"]),
            license: first(item, &["/license", "/cardData/license"]),
            repo: weights,
            format: String::new(),
            quantization,
            knowledge_cutoff: first(item, &["/knowledge_cutoff"]),
            retires: date(
                item,
                &[
                    "/expiration_date",
                    "/retirement_date",
                    "/model_spec/deprecation/date",
                ],
            ),
            size_bytes: wide(item, "/safetensors/totalFileSize"),
            parameters: wide(item, "/safetensors/total"),
            downloads: wide(item, "/downloads"),
            likes: wide(item, "/likes"),
            max_output,
            dimensions: number(item, &["/dimensions", "/model_spec/embeddingDimensions"]),
            voices: list(
                item,
                &[
                    "/supported_voices",
                    "/supported_parameters/voices",
                    "/model_spec/voices",
                    "/voices",
                ],
            )
            .len() as u64,
            inputs: names(
                item,
                &["/architecture/input_modalities", "/input_modalities"],
            ),
            outputs: names(
                item,
                &["/architecture/output_modalities", "/output_modalities"],
            ),
            capabilities,
            resolutions: names(
                item,
                &[
                    "/supported_parameters/resolution",
                    "/supported_parameters/resolutions",
                ],
            ),
            hosts: live
                .iter()
                .filter_map(|host| {
                    host.as_str()
                        .or_else(|| host.get("provider_name")?.as_str())
                        .or_else(|| host.get("provider")?.as_str())
                })
                .take(LIST_LIMIT)
                .map(str::to_string)
                .collect(),
        }
    }
}

/// Drops a creation date that every model of a list shares, which is only when the list was made.
pub(crate) fn drop_shared_date(models: &mut [super::ChoiceModel]) {
    let Some(shared) = models.first().map(|model| model.details.created.clone()) else {
        return;
    };
    if models.len() > 1 && models.iter().all(|model| model.details.created == shared) {
        for model in models {
            model.details.created.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::ChoiceModel;
    use serde_json::json;

    #[test]
    fn reads_what_providers_list() {
        let routed = Details::listed(
            "openrouter",
            "org/model",
            &json!({
                "description": "A model.", "created": 1_700_000_000, "hugging_face_id": "org/Model",
                "knowledge_cutoff": "2026-02-28", "expiration_date": "2027-01-10",
                "architecture": {"input_modalities": ["text", "image"], "output_modalities": ["text"]},
                "top_provider": {"max_completion_tokens": 4096},
                "supported_parameters": ["reasoning", "tools"], "supported_voices": ["a", "b"],
            }),
        );
        assert_eq!(routed.description, "A model.");
        assert_eq!(routed.created, "2023-11-14T22:13:20.000Z");
        assert_eq!(routed.repo, "org/Model");
        assert_eq!(routed.retires, "2027-01-10");
        assert_eq!(routed.max_output, 4096);
        assert_eq!(routed.voices, 2);
        assert_eq!(routed.inputs, ["text", "image"]);
        assert_eq!(routed.outputs, ["text"]);
        assert_eq!(routed.capabilities, ["reasoning", "tools"]);

        let venice = Details::listed(
            "venice",
            "x",
            &json!({"owned_by": "venice.ai", "model_spec": {
                "description": "V", "modelSource": "https://huggingface.co/BAAI/bge-m3",
                "embeddingDimensions": 1024, "capabilities": {"quantization": "not-available", "supportsReasoning": true},
            }}),
        );
        assert_eq!(venice.author, "");
        assert_eq!(venice.repo, "BAAI/bge-m3");
        assert_eq!(venice.dimensions, 1024);
        assert_eq!(venice.quantization, "");
        assert_eq!(venice.capabilities, ["reasoning"]);

        let hub = Details::listed(
            "huggingface",
            "zai/glm:fastest",
            &json!({
                "owned_by": "zai", "downloads": 9, "likes": 2, "lastModified": "2024-01-01",
                "cardData": {"license": "mit"}, "safetensors": {"total": 5_000_000_000u64, "totalFileSize": 10},
                "providers": [
                    {"provider_name": "One", "status": "live", "supports_tools": true, "max_completion_tokens": 8},
                    {"provider": "two"}, {"provider": "gone", "status": "error"},
                ],
            }),
        );
        assert_eq!(hub.repo, "zai/glm");
        assert_eq!(hub.author, "zai");
        assert_eq!(hub.license, "mit");
        assert_eq!(
            (hub.downloads, hub.likes, hub.parameters, hub.size_bytes),
            (9, 2, 5_000_000_000, 10)
        );
        assert_eq!(hub.hosts, ["One", "two"]);
        assert_eq!(hub.max_output, 8);
        assert_eq!(hub.capabilities, ["tools"]);

        let image = Details::listed(
            "nanogpt",
            "img",
            &json!({
                "description": "x".repeat(DESCRIPTION_LIMIT + 1), "created": 0, "hugging_face_id": "../x",
                "input_modalities": [{"type": "text"}], "reasoning": {},
                "supported_parameters": {"resolution": {"values": ["1K", "2K"]}}, "providers": ["fireworks"],
            }),
        );
        assert!(image.description.ends_with('…'));
        assert!(image.created.is_empty() && image.repo.is_empty());
        assert_eq!(image.inputs, ["text"]);
        assert_eq!(image.resolutions, ["1K", "2K"]);
        assert_eq!(image.hosts, ["fireworks"]);
        assert!(Details::listed("custom", "a", &json!({})).is_empty());
    }

    #[test]
    fn drops_a_date_the_whole_list_shares() {
        let model = |created: &str| {
            let mut model = ChoiceModel::new("api:", "x", "m", "m");
            model.details.created = created.into();
            model
        };
        drop_shared_date(&mut []);
        let mut same = [model("a"), model("a")];
        drop_shared_date(&mut same);
        assert!(same[0].details.created.is_empty());
        let mut mixed = [model("a"), model("b")];
        drop_shared_date(&mut mixed);
        assert_eq!(mixed[0].details.created, "a");
    }
}

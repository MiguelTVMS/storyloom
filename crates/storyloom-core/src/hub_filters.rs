//! Hugging Face filters and sorts for Local model search.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};

/// Every filter Local search sends to Hugging Face or applies while fetching.
pub const FILTERS: [&str; 25] = [
    "library",
    "task",
    "license",
    "language",
    "min_parameters",
    "max_parameters",
    "quantization",
    "relation",
    "base_model",
    "author",
    "apps",
    "hardware",
    "inference_provider",
    "inference",
    "deploy",
    "tags",
    "dataset",
    "paper",
    "region",
    "gated",
    "created_after",
    "created_before",
    "repo",
    "min_downloads",
    "min_likes",
];
pub const UPDATED_AFTER: &str = "updated_after";

/// Every sort Local search offers.
pub const SORTS: [&str; 12] = [
    "recommended",
    "trending",
    "downloads",
    "likes",
    "likes30d",
    "updated",
    "created",
    "oldest",
    "most_params",
    "least_params",
    "id",
    "id_desc",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HubFilters(pub BTreeMap<String, String>);

fn known(key: &str) -> bool {
    key == UPDATED_AFTER || FILTERS.contains(&key)
}

fn values(text: &str) -> Vec<&str> {
    text.split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .collect()
}

fn invalid(key: &str, value: &str) -> Error {
    Error::msg(format!("invalid {key} filter: {value}"))
}

/// A parameter count such as 7B, 500M, or a plain number.
pub fn parameters(key: &str, value: &str) -> Result<u64> {
    let upper = value.trim().to_ascii_uppercase();
    let (number, scale) = match upper.chars().last() {
        Some('K') => (&upper[..upper.len() - 1], 1e3),
        Some('M') => (&upper[..upper.len() - 1], 1e6),
        Some('B') => (&upper[..upper.len() - 1], 1e9),
        Some('T') => (&upper[..upper.len() - 1], 1e12),
        _ => (upper.as_str(), 1.0),
    };
    let count = number
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|count| count.is_finite() && *count >= 0.0);
    count
        .map(|count| (count * scale).round() as u64)
        .ok_or_else(|| invalid(key, value))
}

fn date(key: &str, value: &str) -> Result<String> {
    let bytes = value.as_bytes();
    let shaped = bytes.len() >= 10
        && bytes[..10].iter().enumerate().all(|(at, byte)| {
            if at == 4 || at == 7 {
                *byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        });
    if shaped {
        Ok(value.to_string())
    } else {
        Err(invalid(key, value))
    }
}

fn whole(key: &str, value: &str) -> Result<u64> {
    value
        .replace(['_', ','], "")
        .parse()
        .map_err(|_| invalid(key, value))
}

fn any_of(list: &[&str]) -> String {
    if list.len() > 1 {
        format!("or:{}", list.join(","))
    } else {
        list.concat()
    }
}

impl HubFilters {
    /// Reads filters from an object whose values are text, numbers, switches, or lists.
    pub fn from_value(value: Option<&Value>) -> Result<Self> {
        let parsed;
        let value = match value {
            None | Some(Value::Null) => return Ok(Self::default()),
            Some(Value::String(raw)) if raw.trim().is_empty() => return Ok(Self::default()),
            Some(Value::String(raw)) => {
                parsed = serde_json::from_str::<Value>(raw)?;
                &parsed
            }
            Some(value) => value,
        };
        let object = value
            .as_object()
            .ok_or_else(|| Error::msg("filters must be an object"))?;
        let text = |value: &Value| match value {
            Value::String(text) => text.trim().to_string(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        let filters = object
            .iter()
            .map(|(key, value)| {
                let joined = match value {
                    Value::Array(items) => items.iter().map(text).collect::<Vec<_>>().join(","),
                    other => text(other),
                };
                (key.clone(), joined)
            })
            .filter(|(_, value)| !value.is_empty())
            .collect();
        let filters = Self(filters);
        filters.check()?;
        Ok(filters)
    }

    pub fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or("", |value| value.trim())
    }

    pub fn is_empty(&self) -> bool {
        self.0.values().all(|value| value.trim().is_empty())
    }

    pub fn check(&self) -> Result<()> {
        if let Some(key) = self.0.keys().find(|key| !known(key)) {
            return Err(Error::msg(format!("unknown search filter: {key}")));
        }
        self.params()?;
        self.limits()?;
        Ok(())
    }

    /// Whether the search asks for gated repositories.
    pub fn gated(&self) -> bool {
        matches!(self.get("gated"), "true" | "yes")
    }

    /// Whether some filters are applied by the app while it reads results.
    pub fn reads_more(&self) -> bool {
        ["min_downloads", "min_likes", UPDATED_AFTER]
            .iter()
            .any(|key| !self.get(key).is_empty())
    }

    fn limits(&self) -> Result<(u64, u64, String)> {
        let count = |key| {
            if self.get(key).is_empty() {
                Ok(0)
            } else {
                whole(key, self.get(key))
            }
        };
        let since = self.get(UPDATED_AFTER);
        let since = if since.is_empty() {
            String::new()
        } else {
            date(UPDATED_AFTER, since)?
        };
        Ok((count("min_downloads")?, count("min_likes")?, since))
    }

    pub fn keeps(&self, downloads: u64, likes: u64, updated: &str) -> bool {
        let (least, liked, since) = self.limits().unwrap_or_default();
        downloads >= least && likes >= liked && (since.is_empty() || updated >= since.as_str())
    }

    /// The tags and query parameters for `/api/models`.
    pub fn params(&self) -> Result<(Vec<String>, Vec<(&'static str, String)>)> {
        let mut tags: Vec<String> = Vec::new();
        let mut params = Vec::new();
        for key in ["library", "language", "quantization", "deploy", "tags"] {
            tags.extend(values(self.get(key)).into_iter().map(str::to_string));
        }
        for (key, prefix) in [
            ("license", "license:"),
            ("region", "region:"),
            ("base_model", "base_model:"),
        ] {
            for value in values(self.get(key)) {
                tags.push(if value.starts_with(prefix) {
                    value.to_string()
                } else {
                    format!("{prefix}{value}")
                });
            }
        }
        let tasks = values(self.get("task"));
        match tasks.as_slice() {
            [] => {}
            [task] => params.push(("pipeline_tag", task.to_string())),
            many => tags.push(format!("or:({})", many.join(","))),
        }
        for (key, name) in [
            ("author", "author"),
            ("repo", "id"),
            ("dataset", "datasets"),
            ("paper", "arxivIds"),
        ] {
            let list = values(self.get(key));
            if !list.is_empty() {
                params.push((name, any_of(&list)));
            }
        }
        for (key, name) in [
            ("relation", "base_model_relation"),
            ("apps", "apps"),
            ("hardware", "hardware"),
        ] {
            let list = values(self.get(key));
            if !list.is_empty() {
                params.push((name, list.join(",")));
            }
        }
        let providers = values(self.get("inference_provider"));
        let status = self.get("inference");
        if !providers.is_empty() && !status.is_empty() {
            return Err(Error::msg(
                "choose an inference provider or an inference status, not both",
            ));
        }
        if !providers.is_empty() {
            params.push(("inference_provider", providers.join(",")));
        }
        if !status.is_empty() {
            if !matches!(status, "warm" | "cold" | "frozen") {
                return Err(invalid("inference", status));
            }
            params.push(("inference", status.into()));
        }
        match self.get("gated") {
            "" => {}
            "true" | "yes" => params.push(("gated", "true".into())),
            "false" | "no" => params.push(("gated", "false".into())),
            other => return Err(invalid("gated", other)),
        }
        let mut range = Vec::new();
        for (key, bound) in [("min_parameters", "min"), ("max_parameters", "max")] {
            if !self.get(key).is_empty() {
                range.push(format!("{bound}:{}", parameters(key, self.get(key))?));
            }
        }
        if !range.is_empty() {
            params.push(("num_parameters", range.join(",")));
        }
        let after = self.get("created_after");
        if !after.is_empty() {
            params.push(("createdAt%5Bgte%5D", date("created_after", after)?));
        }
        let before = self.get("created_before");
        if !before.is_empty() {
            let mut before = date("created_before", before)?;
            if before.len() == 10 {
                before.push_str("T23:59:59Z");
            }
            params.push(("createdAt%5Blte%5D", before));
        }
        Ok((tags, params))
    }
}

/// The Hugging Face sort and direction for an app sort, when the app sort names one.
pub fn order(sort: Option<&str>) -> Option<(&'static str, &'static str)> {
    Some(match sort? {
        "trending" => ("trendingScore", "-1"),
        "downloads" => ("downloads", "-1"),
        "likes" | "popularity" => ("likes", "-1"),
        "likes30d" => ("likes30d", "-1"),
        "updated" => ("lastModified", "-1"),
        "created" => ("createdAt", "-1"),
        "oldest" => ("createdAt", "1"),
        "most_params" => ("num_parameters", "-1"),
        "least_params" => ("num_parameters", "1"),
        "id" => ("id", "1"),
        "id_desc" => ("id", "-1"),
        _ => return None,
    })
}

/// Whether a sort needs metadata beyond downloads, likes, and the update date.
pub fn needs_rank(sort: Option<&str>) -> bool {
    order(sort).is_some_and(|(name, _)| !matches!(name, "downloads" | "likes" | "lastModified"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn filters_become_hub_parameters() {
        let filters = HubFilters::from_value(Some(&json!({
            "library": ["gguf", "transformers"], "task": "text-generation", "license": "mit", "language": "pt",
            "min_parameters": "0.5B", "max_parameters": "8B", "quantization": "4-bit", "relation": "quantized,finetune",
            "base_model": "a/b", "author": "x,y", "apps": "ollama", "hardware": "rtx-4090", "inference_provider": "all",
            "deploy": "deploy:azure", "tags": "moe", "dataset": "d/e", "paper": "2407.21783", "region": "region:eu",
            "gated": false, "created_after": "2026-01-01", "created_before": "2026-02-01", "repo": "x/z",
            "min_downloads": 10, "min_likes": "2", "updated_after": "2026-01-01", "inference": null
        })))
        .unwrap();
        let (tags, params) = filters.params().unwrap();
        for tag in [
            "gguf",
            "transformers",
            "pt",
            "4-bit",
            "deploy:azure",
            "moe",
            "license:mit",
            "region:eu",
            "base_model:a/b",
        ] {
            assert!(tags.iter().any(|found| found == tag), "{tag}");
        }
        let param = |name: &str| {
            params
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.as_str())
                .unwrap()
        };
        assert_eq!(param("pipeline_tag"), "text-generation");
        assert_eq!(param("author"), "or:x,y");
        assert_eq!(param("id"), "x/z");
        assert_eq!(param("num_parameters"), "min:500000000,max:8000000000");
        assert_eq!(param("createdAt%5Blte%5D"), "2026-02-01T23:59:59Z");
        assert_eq!(param("gated"), "false");
        assert!(filters.reads_more() && !filters.gated() && !filters.is_empty());
        assert!(filters.keeps(10, 2, "2026-01-02T00:00:00Z"));
        assert!(!filters.keeps(9, 2, "2026-01-02"));
        assert!(!filters.keeps(10, 2, "2025-12-31"));

        let more = HubFilters::from_value(Some(&json!("{\"task\":\"a,b\",\"inference\":\"warm\",\"gated\":\"true\",\"created_before\":\"2026-01-01T00:00:00Z\"}"))).unwrap();
        let (tags, params) = more.params().unwrap();
        assert_eq!(tags, ["or:(a,b)"]);
        assert!(params.contains(&("inference", "warm".into())));
        assert!(more.gated());
        for empty in [None, Some(Value::Null), Some(json!(" "))] {
            assert!(HubFilters::from_value(empty.as_ref()).unwrap().is_empty());
        }
        for bad in [
            json!([]),
            json!({"nope": "x"}),
            json!({"inference": "hot"}),
            json!({"gated": "maybe"}),
            json!({"min_parameters": "lots"}),
            json!({"created_after": "soon"}),
            json!({"min_likes": "x"}),
            json!({"inference": "warm", "inference_provider": "all"}),
        ] {
            assert!(HubFilters::from_value(Some(&bad)).is_err(), "{bad}");
        }
        assert_eq!(parameters("p", "2K").unwrap(), 2_000);
        assert_eq!(parameters("p", "3m").unwrap(), 3_000_000);
        assert_eq!(parameters("p", "1T").unwrap(), 1_000_000_000_000);
        assert_eq!(parameters("p", "42").unwrap(), 42);
        assert!(SORTS[1..].iter().all(|sort| order(Some(sort)).is_some()));
        assert!(order(Some("recommended")).is_none());
        assert!(needs_rank(Some("trending")) && !needs_rank(Some("likes")));
    }
}

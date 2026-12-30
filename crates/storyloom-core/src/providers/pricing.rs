//! The prices OpenRouter lists for its models.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{api, lock, text, ChoiceModel, Preset};
use crate::paths::AppPaths;

const MILLION: f64 = 1_000_000.0;
const KEPT: Duration = Duration::from_secs(600);

/// One charge of a model's price, in US dollars per `unit`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Charge {
    /// "input", "output", "image", "image_output", "audio_output", or "request".
    pub kind: String,
    /// "million_tokens", "million_characters", "million_bytes", "image", "megapixel", "request", or "minute".
    pub unit: String,
    pub usd: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Price {
    pub free: bool,
    /// The price depends on the model a router picks.
    pub variable: bool,
    /// The charges are the lowest of several sizes or hosts.
    pub from: bool,
    pub charges: Vec<Charge>,
}

impl Price {
    fn of(charges: Vec<Charge>) -> Self {
        let charges: Vec<Charge> = charges
            .into_iter()
            .filter(|charge| charge.usd > 0.0)
            .collect();
        Self {
            free: charges.is_empty(),
            charges,
            ..Self::default()
        }
    }
}

fn charge(kind: &str, unit: &str, usd: f64) -> Charge {
    Charge {
        kind: kind.into(),
        unit: unit.into(),
        usd,
    }
}

fn amount(value: &Value) -> Option<f64> {
    let number = value
        .as_f64()
        .or_else(|| value.as_str()?.trim().parse().ok())?;
    number.is_finite().then_some(number)
}

/// The price of a model from one of OpenRouter's model lists.
pub(crate) fn listed(item: &Value, kind: &str) -> Option<Price> {
    let pricing = item.get("pricing")?.as_object()?;
    let read = |key: &str| pricing.get(key).and_then(amount);
    let input = read("prompt")?;
    let output = read("completion").unwrap_or(0.0);
    if input < 0.0 || output < 0.0 {
        return Some(Price {
            variable: true,
            ..Price::default()
        });
    }
    let tokens = |kind: &str, usd: f64| charge(kind, "million_tokens", usd * MILLION);
    let mut charges = match kind {
        "audio" if input == 0.0 && output > 0.0 => vec![charge("output", "minute", output * 60.0)],
        "audio" if output == 0.0 => {
            let unit = if text(item, "/id").starts_with("fish-audio/") {
                "million_bytes"
            } else {
                "million_characters"
            };
            vec![charge("input", unit, input * MILLION)]
        }
        _ => vec![tokens("input", input), tokens("output", output)],
    };
    for key in ["image_output", "audio_output"] {
        charges.push(tokens(key, read(key).unwrap_or(0.0)));
    }
    charges.push(charge("request", "request", read("request").unwrap_or(0.0)));
    Some(Price::of(charges))
}

fn image_charge(entry: &Value) -> Option<Charge> {
    let usd = amount(entry.get("cost_usd")?).filter(|usd| *usd >= 0.0)?;
    let kind = match text(entry, "/billable") {
        "output_image" => "image",
        "input_text" => "input",
        _ => return None,
    };
    Some(match text(entry, "/unit") {
        "token" => charge(kind, "million_tokens", usd * MILLION),
        unit @ ("image" | "megapixel" | "request") => charge(kind, unit, usd),
        _ => return None,
    })
}

/// The price of an image model from its hosts' endpoints.
pub(crate) fn image(answer: &Value) -> Option<Price> {
    let mut lowest: Vec<Charge> = Vec::new();
    let mut from = false;
    let mut seen = false;
    for endpoint in answer.get("endpoints")?.as_array()? {
        for entry in endpoint
            .get("pricing")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(found) = image_charge(entry) else {
                continue;
            };
            seen = true;
            match lowest
                .iter_mut()
                .find(|kept| kept.kind == found.kind && kept.unit == found.unit)
            {
                Some(kept) => {
                    from |= kept.usd != found.usd;
                    kept.usd = kept.usd.min(found.usd);
                }
                None => lowest.push(found),
            }
        }
    }
    lowest.sort_by_key(|charge| charge.kind != "input");
    seen.then(|| Price {
        from,
        ..Price::of(lowest)
    })
}

type Kept = HashMap<(PathBuf, String), (Instant, Price)>;

fn kept() -> &'static Mutex<Kept> {
    static KEPT_PRICES: OnceLock<Mutex<Kept>> = OnceLock::new();
    KEPT_PRICES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Adds prices to OpenRouter image models, whose list leaves them out.
pub(crate) fn price_images(
    paths: &AppPaths,
    preset: &'static Preset,
    items: &[Value],
    models: &mut [ChoiceModel],
) {
    let key = |model: &str| (paths.home.clone(), model.to_string());
    let mut wanted = Vec::new();
    for model in models.iter_mut() {
        let saved = lock(kept())
            .get(&key(&model.model))
            .filter(|(at, _)| at.elapsed() < KEPT)
            .map(|(_, price)| price.clone());
        if saved.is_some() {
            model.price = saved;
            continue;
        }
        let path = items
            .iter()
            .find(|item| text(item, "/id") == model.model)
            .map_or("", |item| text(item, "/endpoints"));
        if let Some(path) = path
            .strip_prefix("/api/v1")
            .filter(|path| path.starts_with("/images/models/"))
        {
            wanted.push((model.model.clone(), path.to_string()));
        }
    }
    if wanted.is_empty() {
        return;
    }
    let asked: Vec<&str> = wanted.iter().map(|(_, path)| path.as_str()).collect();
    let answers = api::fetch_each(paths, preset, &asked, 10);
    for ((id, _), answer) in wanted.iter().zip(answers) {
        let Some(price) = answer.as_ref().and_then(image) else {
            continue;
        };
        lock(kept()).insert(key(id), (Instant::now(), price.clone()));
        if let Some(model) = models.iter_mut().find(|model| &model.model == id) {
            model.price = Some(price);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_listed_prices() {
        let item = |id: &str, pricing: Value| json!({"id": id, "pricing": pricing});
        let chat = listed(&item("a", json!({"prompt": "0.000002", "completion": "0.00001", "request": "0.5", "image_output": "0.00003"})), "").unwrap();
        assert_eq!(chat.charges.len(), 4);
        assert!((chat.charges[0].usd - 2.0).abs() < 1e-9);
        assert!(
            listed(&item("a", json!({"prompt": "0", "completion": "0"})), "")
                .unwrap()
                .free
        );
        assert!(
            listed(&item("a", json!({"prompt": "-1", "completion": "-1"})), "")
                .unwrap()
                .variable
        );
        assert!(listed(&json!({"id": "a"}), "").is_none());
        assert!(listed(&item("a", json!({"prompt": "x"})), "").is_none());
        let unit = |id: &str, prompt: &str, completion: &str| {
            listed(
                &item(id, json!({"prompt": prompt, "completion": completion})),
                "audio",
            )
            .unwrap()
            .charges[0]
                .unit
                .clone()
        };
        assert_eq!(unit("elevenlabs/x", "0.00008", "0"), "million_characters");
        assert_eq!(unit("fish-audio/x", "0.00001", "0"), "million_bytes");
        assert_eq!(unit("seed", "0", "0.0025"), "minute");
        assert_eq!(unit("gemini", "0.000001", "0.00001"), "million_tokens");
    }

    #[test]
    fn reads_image_prices() {
        let answer = json!({"endpoints": [
            {"pricing": [
                {"billable": "output_image", "unit": "image", "cost_usd": 0.04},
                {"billable": "output_image", "unit": "image", "cost_usd": 0.02},
                {"billable": "input_text", "unit": "token", "cost_usd": 0.000001},
                {"billable": "input_image", "unit": "image", "cost_usd": 0.01},
                {"billable": "output_image", "unit": "odd", "cost_usd": 1},
            ]},
            {},
        ]});
        let price = image(&answer).unwrap();
        assert!(price.from);
        assert_eq!(price.charges[0].kind, "input");
        assert_eq!(price.charges[1].usd, 0.02);
        assert!(image(&json!({"endpoints": []})).is_none());
    }
}

//! Image, speech, embedding, and guard models from API providers.

use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::{json, Value};

use super::api::{self, fetch, fetch_json, flag, listing};
use super::{
    client, count, endpoint, has, preset, split_id, text, ChoiceModel, Image, Kind, Preset, API,
};
use crate::error::{Error, Result};
use crate::paths::AppPaths;

const LIST: u64 = 30;
const MAKE: u64 = 300;
const HUB: &str = "https://huggingface.co/api/models";
const ROUTER: &str = "https://router.huggingface.co";

/// Hugging Face speech models the router serves, with a voice each one takes.
const HUB_VOICES: &[(&str, &str)] = &[
    ("hexgrad/Kokoro-82M", "af_heart"),
    ("canopylabs/orpheus-3b-0.1-ft", "tara"),
    ("sesame/csm-1b", "conversational_a"),
    ("ResembleAI/chatterbox-turbo", "default"),
];

pub fn list_models(paths: &AppPaths, provider: &str, kind: &str) -> Result<Vec<ChoiceModel>> {
    if matches!(kind, "" | "conversation" | "image_recognition") {
        return api::list_models(paths, provider);
    }
    let preset = preset(provider)?;
    if !super::registry::supported_by(paths, preset.id)?.contains(&kind) {
        return Err(Error::msg(format!("this provider cannot serve {kind}")));
    }
    let mut models = match (preset.id, kind) {
        ("huggingface", "image_generation" | "audio" | "embedding") => {
            hub_models(paths, preset, kind)?
        }
        ("together", "audio") => listing(&fetch_json(paths, preset, "/voices", None, LIST)?)?
            .iter()
            .filter(|item| {
                item["voices"]
                    .as_array()
                    .is_some_and(|voices| !voices.is_empty())
            })
            .filter_map(|item| {
                let id = item["model"].as_str()?;
                let mut model = ChoiceModel::new(API, preset.id, id, id);
                model.details = super::details::Details::listed(preset.id, id, item);
                Some(model)
            })
            .collect(),
        (_, "guard") => guard_models(paths, preset)?,
        _ => {
            let answer = fetch_json(paths, preset, catalog(preset.id, kind), None, LIST)?;
            let items = listing(&answer)?;
            let mut models: Vec<ChoiceModel> = items
                .iter()
                .filter_map(|item| media_choice(preset, kind, item))
                .collect();
            if preset.id == "openrouter" && kind == "image_generation" {
                super::pricing::price_images(paths, preset, items, &mut models);
            }
            models
        }
    };
    super::details::drop_shared_date(&mut models);
    for model in &mut models {
        model.kind = kind.to_string();
        model.vision = false;
    }
    models.sort_by_key(|model| model.name.to_lowercase());
    Ok(models)
}

fn catalog(provider: &str, kind: &str) -> &'static str {
    match (provider, kind) {
        ("openrouter" | "nanogpt", "image_generation") => "/images/models",
        ("openrouter", "audio") => "/models?output_modalities=speech",
        ("openrouter", "embedding") => "/embeddings/models",
        ("nanogpt", "audio") => "/audio-models?detailed=true",
        ("nanogpt", "embedding") => "/embedding-models?detailed=true",
        ("venice", "image_generation") => "/models?type=image",
        ("venice", "audio") => "/models?type=tts",
        ("venice", "embedding") => "/models?type=embedding",
        _ => "/models",
    }
}

fn strings<'a>(value: &'a Value, path: &str) -> Vec<&'a str> {
    let found = value.pointer(path).unwrap_or(&Value::Null);
    let list = found.get("values").unwrap_or(found);
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

fn any(id: &str, words: &[&str]) -> bool {
    words.iter().any(|word| id.contains(word))
}

fn named(preset: &Preset, item: &Value, id: &str) -> ChoiceModel {
    let name = ["/name", "/display_name", "/model_spec/name"]
        .iter()
        .map(|path| text(item, path))
        .find(|name| !name.is_empty())
        .unwrap_or(id);
    let mut model = ChoiceModel::new(API, preset.id, id, name);
    model.context = [
        "/context_length",
        "/context_window",
        "/max_tokens",
        "/model_spec/maxInputTokens",
    ]
    .iter()
    .find_map(|path| count(item, path));
    if preset.id == "openrouter" {
        model.price = super::pricing::listed(item, "");
    }
    model.details = super::details::Details::listed(preset.id, id, item);
    model
}

pub(crate) fn media_choice(preset: &Preset, kind: &str, item: &Value) -> Option<ChoiceModel> {
    let id = item
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())?;
    if flag(item, "/available") == Some(false)
        || flag(item, "/active") == Some(false)
        || flag(item, "/model_spec/offline") == Some(true)
        || has(item, "/architecture/input_modalities", "text") == Some(false)
        || has(item, "/input_modalities", "text") == Some(false)
    {
        return None;
    }
    let lower = id.to_lowercase();
    let listed = text(item, "/type");
    let fits = match (preset.id, kind) {
        ("openrouter", "image_generation") => {
            let formats = strings(item, "/supported_parameters/output_format");
            let needs = item
                .pointer("/supported_parameters/input_references/min")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            needs == 0
                && (formats.is_empty()
                    || formats
                        .iter()
                        .any(|format| matches!(*format, "png" | "jpeg" | "webp")))
        }
        ("openrouter", "audio") => has(item, "/endpoints", "/api/v1/audio/speech").unwrap_or(true),
        ("openrouter", "embedding") => {
            has(item, "/endpoints", "/api/v1/embeddings").unwrap_or(true)
        }
        ("nanogpt", "image_generation") => {
            flag(item, "/capabilities/image_generation") != Some(false)
                && !any(
                    &lower,
                    &[
                        "edit",
                        "svg",
                        "vector",
                        "upscale",
                        "image-to-image",
                        "inpaint",
                    ],
                )
        }
        ("nanogpt", "audio") => {
            text(item, "/category") == "audio_tts"
                && !strings(item, "/supported_parameters/voices").is_empty()
        }
        ("nanogpt", "embedding") => true,
        ("venice", "image_generation") => listed == "image",
        ("venice", "audio") => listed == "tts",
        ("venice", "embedding") => listed == "embedding",
        ("openai", "image_generation") => lower.starts_with("gpt-image"),
        ("openai", "audio") => lower.starts_with("gpt-audio") && !lower.contains("mini"),
        ("openai", "embedding") => lower.starts_with("text-embedding"),
        ("groq", "audio") => any(&lower, &["orpheus", "tts"]),
        (_, "image_generation") => {
            listed == "image"
                || has(item, "/architecture/output_modalities", "image") == Some(true)
                || any(
                    &lower,
                    &[
                        "flux",
                        "stable-diffusion",
                        "sdxl",
                        "gpt-image",
                        "dall-e",
                        "imagen",
                        "-image",
                    ],
                )
        }
        (_, "audio") => {
            matches!(listed, "tts" | "audio")
                || has(item, "/architecture/output_modalities", "speech") == Some(true)
                || (any(
                    &lower,
                    &["tts", "kokoro", "orpheus", "chatterbox", "speech"],
                ) && !any(&lower, &["whisper", "transcribe", "asr"]))
        }
        (_, "embedding") => {
            listed == "embedding"
                || has(item, "/architecture/output_modalities", "embeddings") == Some(true)
                || crate::embed_runtime::looks_like_embedding(&lower, "")
        }
        _ => false,
    };
    fits.then(|| {
        let mut model = named(preset, item, id);
        if preset.id == "openrouter" {
            model.price = super::pricing::listed(item, kind);
        }
        model
    })
}

fn guard_models(paths: &AppPaths, preset: &'static Preset) -> Result<Vec<ChoiceModel>> {
    let path = if preset.id == "nanogpt" {
        "/models?detailed=true"
    } else {
        "/models"
    };
    let answer = fetch_json(paths, preset, path, None, LIST)?;
    let mut models: Vec<ChoiceModel> = listing(&answer)?
        .iter()
        .filter_map(|item| {
            let id = item.get("id").and_then(Value::as_str)?;
            let lower = id.to_lowercase();
            let moderation =
                lower.contains("moderation") && matches!(preset.id, "openai" | "custom");
            let guard = crate::recommended::looks_like_guard(id)
                && !lower.contains("prompt-guard")
                && readable_guard(id);
            let usable =
                flag(item, "/available") != Some(false) && flag(item, "/active") != Some(false);
            ((moderation || guard) && usable).then(|| named(preset, item, id))
        })
        .collect();
    if preset.id == "nanogpt" {
        let answer = fetch_json(
            paths,
            preset,
            "/moderation-models?detailed=true",
            None,
            LIST,
        )?;
        for item in listing(&answer)? {
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                if !models.iter().any(|model| model.model == id) {
                    models.push(named(preset, item, id));
                }
            }
        }
    }
    Ok(models)
}

fn hub_listing(
    paths: &AppPaths,
    preset: &'static Preset,
    provider: &str,
    task: &str,
    limit: u32,
) -> Result<Vec<Value>> {
    let url = format!("{HUB}?inference_provider={provider}&pipeline_tag={task}&sort=downloads&limit={limit}&expand[]=inferenceProviderMapping&expand[]=author&expand[]=downloads&expand[]=likes&expand[]=createdAt&expand[]=lastModified&expand[]=cardData&expand[]=safetensors");
    Ok(listing(&fetch_json(paths, preset, &url, None, LIST)?)?.clone())
}

fn live(item: &Value, provider: &str) -> bool {
    item["inferenceProviderMapping"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|entry| {
            text(entry, "/provider") == provider
                && text(entry, "/status") == "live"
                && text(entry, "/type") != "tag-filter"
        })
}

fn hub_models(paths: &AppPaths, preset: &'static Preset, kind: &str) -> Result<Vec<ChoiceModel>> {
    let (provider, task, limit) = match kind {
        "image_generation" => ("fal-ai", "text-to-image", 1000),
        "audio" => ("all", "text-to-speech", 100),
        _ => ("hf-inference", "sentence-similarity", 100),
    };
    Ok(hub_listing(paths, preset, provider, task, limit)?
        .iter()
        .filter_map(|item| {
            let id = item["id"].as_str()?;
            let usable = if kind == "audio" {
                HUB_VOICES.iter().any(|(model, _)| *model == id)
            } else {
                live(item, provider)
            };
            usable.then(|| {
                let mut model = ChoiceModel::new(API, preset.id, id, id);
                model.details = super::details::Details::listed(preset.id, id, item);
                model
            })
        })
        .collect())
}

fn owner<'a>(paths: &AppPaths, id: &'a str, kind: &str) -> Result<(&'static Preset, &'a str)> {
    let saved = super::saved_model(paths, id)?;
    let (source, provider, model) = split_id(id)?;
    if source != Kind::Api
        || saved.kind != kind
        || !super::registry::supported_by(paths, provider)?.contains(&kind)
    {
        return Err(Error::msg(format!("{id} cannot be used for {kind}")));
    }
    Ok((preset(provider)?, model))
}

fn find(paths: &AppPaths, preset: &'static Preset, kind: &str, model: &str) -> Value {
    fetch_json(paths, preset, catalog(preset.id, kind), None, LIST)
        .ok()
        .and_then(|answer| {
            listing(&answer)
                .ok()?
                .iter()
                .find(|item| text(item, "/id") == model)
                .cloned()
        })
        .unwrap_or(Value::Null)
}

fn decode(data: &str) -> Result<Vec<u8>> {
    let data = data.split_once("base64,").map_or(data, |(_, rest)| rest);
    STANDARD
        .decode(data.trim())
        .map_err(|_| Error::msg("the provider sent a file that cannot be read"))
}

/// Downloads a file the provider linked to, without sending the sign-in along.
fn download(paths: &AppPaths, url: &str) -> Result<Vec<u8>> {
    if url.starts_with("data:") {
        return decode(url);
    }
    if !url.starts_with("https://") {
        return Err(Error::msg("the provider sent a file that cannot be read"));
    }
    let http = client(None, Some(MAKE))?;
    api::read_bytes(http.get(endpoint(paths, url)?), &[])
}

fn aspect(width: u32, height: u32) -> &'static str {
    let ratio = f64::from(width.max(1)) / f64::from(height.max(1));
    [
        ("16:9", 16.0 / 9.0),
        ("3:2", 1.5),
        ("4:3", 4.0 / 3.0),
        ("1:1", 1.0),
        ("3:4", 0.75),
        ("2:3", 2.0 / 3.0),
        ("9:16", 9.0 / 16.0),
    ]
    .into_iter()
    .min_by(|a, b| (a.1 - ratio).abs().total_cmp(&(b.1 - ratio).abs()))
    .map_or("1:1", |(name, _)| name)
}

pub struct Picture {
    pub bytes: Vec<u8>,
    pub extension: &'static str,
    pub references: usize,
}

pub fn image(
    paths: &AppPaths,
    id: &str,
    prompt: &str,
    width: u32,
    height: u32,
    references: &[&Path],
) -> Result<Picture> {
    let (preset, model) = owner(paths, id, "image_generation")?;
    super::consent::require(paths, id, super::consent::Purpose::ImageGeneration)?;
    let mut used = 0;
    let bytes = match preset.id {
        "huggingface" => {
            let info = fetch_json(
                paths,
                preset,
                &format!("{HUB}/{model}?expand[]=inferenceProviderMapping"),
                None,
                LIST,
            )?;
            let mapped = text(&info, "/inferenceProviderMapping/fal-ai/providerId");
            if mapped.is_empty() || text(&info, "/inferenceProviderMapping/fal-ai/status") != "live"
            {
                return Err(Error::msg(format!(
                    "{model} is not available on Hugging Face right now"
                )));
            }
            let answer = fetch_json(
                paths,
                preset,
                &format!("{ROUTER}/fal-ai/{mapped}"),
                Some(&json!({ "prompt": prompt })),
                MAKE,
            )?;
            download(paths, text(&answer, "/images/0/url"))?
        }
        "openrouter" | "nanogpt" => {
            let info = find(paths, preset, "image_generation", model);
            let mut body = json!({ "model": model, "prompt": prompt });
            let formats = strings(&info, "/supported_parameters/output_format");
            if let Some(format) = ["png", "jpeg"]
                .into_iter()
                .find(|format| formats.contains(format))
            {
                body["output_format"] = json!(format);
            }
            let ratio = aspect(width, height);
            if strings(&info, "/supported_parameters/aspect_ratio").contains(&ratio) {
                body["aspect_ratio"] = json!(ratio);
            }
            let room = [
                "/supported_parameters/input_references/max",
                "/supported_parameters/max_input_images",
            ]
            .iter()
            .find_map(|path| count(&info, path))
            .unwrap_or(0) as usize;
            let mut inputs = Vec::new();
            for path in references.iter().take(room.min(4)) {
                inputs.push(json!({ "type": "image_url", "image_url": { "url": Image::read(path)?.data_url() } }));
            }
            used = inputs.len();
            if used > 0 {
                body["input_references"] = json!(inputs);
            }
            picture(
                paths,
                &fetch_json(paths, preset, "/images", Some(&body), MAKE)?,
            )?
        }
        _ => {
            let mut body = json!({ "model": model, "prompt": prompt, "n": 1 });
            if preset.id == "venice" {
                body["output_format"] = json!("png");
                body["response_format"] = json!("b64_json");
            }
            picture(
                paths,
                &fetch_json(paths, preset, "/images/generations", Some(&body), MAKE)?,
            )?
        }
    };
    let unusable = || Error::msg("the provider did not send a PNG, JPEG, or WebP image");
    let extension = match bytes.as_slice() {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xff, 0xd8, ..] => "jpg",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        _ => return Err(unusable()),
    };
    // Only an image that can carry the AI mark is kept.
    crate::image_mark::marked(&bytes, false)?.ok_or_else(unusable)?;
    Ok(Picture {
        bytes,
        extension,
        references: used,
    })
}

fn picture(paths: &AppPaths, answer: &Value) -> Result<Vec<u8>> {
    let data = text(answer, "/data/0/b64_json");
    if !data.is_empty() {
        return decode(data);
    }
    let url = text(answer, "/data/0/url");
    if url.is_empty() {
        return Err(Error::msg("the provider sent no image"));
    }
    download(paths, url)
}

fn voice(paths: &AppPaths, preset: &'static Preset, model: &str) -> Result<String> {
    let lower = model.to_lowercase();
    let first = |info: &Value, path: &str| {
        strings(info, path)
            .first()
            .map(|voice| voice.to_string())
            .unwrap_or_default()
    };
    Ok(match preset.id {
        "openrouter" => first(&find(paths, preset, "audio", model), "/supported_voices"),
        "venice" => first(&find(paths, preset, "audio", model), "/model_spec/voices"),
        "nanogpt" => {
            let info = find(paths, preset, "audio", model);
            let chosen = text(&info, "/supported_parameters/default_voice");
            if chosen.is_empty() {
                first(&info, "/supported_parameters/voices")
            } else {
                chosen.to_string()
            }
        }
        "together" => {
            let answer = fetch_json(paths, preset, "/voices", None, LIST)?;
            listing(&answer)?
                .iter()
                .find(|item| text(item, "/model") == model)
                .map(|item| text(item, "/voices/0/name").to_string())
                .unwrap_or_default()
        }
        "huggingface" => HUB_VOICES
            .iter()
            .find(|(id, _)| *id == model)
            .map(|(_, voice)| voice.to_string())
            .unwrap_or_default(),
        "groq" if lower.contains("arabic") => "fahad".into(),
        "groq" => "troy".into(),
        _ if lower.contains("kokoro") => "af_heart".into(),
        _ => "alloy".into(),
    })
}

pub fn speech(paths: &AppPaths, id: &str, input: &str) -> Result<(Vec<u8>, &'static str)> {
    let (preset, model) = owner(paths, id, "audio")?;
    super::consent::require(paths, id, super::consent::Purpose::Audio)?;
    if preset.id == "openai" {
        let body = json!({
            "model": model,
            "modalities": ["text", "audio"],
            "audio": { "voice": "alloy", "format": "wav" },
            "messages": [
                { "role": "system", "content": "Read the user's text aloud exactly as written. Add nothing." },
                { "role": "user", "content": input },
            ],
        });
        let answer = fetch_json(paths, preset, "/chat/completions", Some(&body), MAKE)?;
        let data = text(&answer, "/choices/0/message/audio/data");
        if data.is_empty() {
            return Err(Error::msg("the provider sent no audio"));
        }
        return Ok((decode(data)?, "wav"));
    }
    let voice = voice(paths, preset, model)?;
    let ask = |input: &str| {
        let mut body = json!({ "model": model, "input": input });
        if !voice.is_empty() {
            body["voice"] = json!(voice);
        }
        match preset.id {
            "openrouter" | "nanogpt" | "together" => body["response_format"] = json!("mp3"),
            "groq" => body["response_format"] = json!("wav"),
            _ => {}
        }
        fetch(paths, preset, "/audio/speech", Some(&body), MAKE)
    };
    let bytes = if preset.id == "groq" {
        let parts = pieces(input, 200)
            .into_iter()
            .map(ask)
            .collect::<Result<Vec<_>>>()?;
        join_wav(parts)?
    } else {
        ask(input)?
    };
    let extension = match bytes.as_slice() {
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', ..] => "wav",
        [b'O', b'g', b'g', b'S', ..] => "ogg",
        [b'f', b'L', b'a', b'C', ..] => "flac",
        [b'I', b'D', b'3', ..] | [0xff, 0xe0..=0xff, ..] => "mp3",
        _ => return Err(Error::msg("the provider sent no audio")),
    };
    Ok((bytes, extension))
}

/// Splits text at spaces so each piece fits a provider's limit.
fn pieces(input: &str, limit: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = input.trim();
    while let Some((cut, _)) = rest.char_indices().nth(limit) {
        let head = &rest[..cut];
        let at = head
            .rfind(char::is_whitespace)
            .filter(|at| *at > 0)
            .unwrap_or(cut);
        out.push(rest[..at].trim());
        rest = rest[at..].trim_start();
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

fn wav_data(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
        let start = at + 8;
        if &bytes[at..at + 4] == b"data" {
            return Some((
                start,
                &bytes[start..start.saturating_add(size).min(bytes.len())],
            ));
        }
        at = start.checked_add(size + size % 2)?;
    }
    None
}

fn join_wav(parts: Vec<Vec<u8>>) -> Result<Vec<u8>> {
    if parts.len() <= 1 {
        return Ok(parts.into_iter().next().unwrap_or_default());
    }
    let unreadable = || Error::msg("the provider sent no audio");
    let (start, _) = wav_data(&parts[0]).ok_or_else(unreadable)?;
    let mut out = parts[0][..start].to_vec();
    for part in &parts {
        out.extend_from_slice(wav_data(part).ok_or_else(unreadable)?.1);
    }
    let total = (out.len() - 8) as u32;
    let data = (out.len() - start) as u32;
    out[4..8].copy_from_slice(&total.to_le_bytes());
    out[start - 4..start].copy_from_slice(&data.to_le_bytes());
    Ok(out)
}

fn vector(value: &Value) -> Option<Vec<f32>> {
    let items = value.as_array()?;
    let mut out: Vec<f32> = if items.first().is_some_and(Value::is_array) {
        // Token vectors are averaged into one.
        let rows: Vec<Vec<f32>> = items.iter().map(vector).collect::<Option<_>>()?;
        let width = rows[0].len();
        (0..width)
            .map(|index| {
                rows.iter()
                    .map(|row| row.get(index).copied().unwrap_or(0.0))
                    .sum::<f32>()
                    / rows.len() as f32
            })
            .collect()
    } else {
        items
            .iter()
            .map(|item| item.as_f64().map(|value| value as f32))
            .collect::<Option<_>>()?
    };
    if out.is_empty() {
        return None;
    }
    let norm = out
        .iter()
        .map(|value| value * value)
        .sum::<f32>()
        .sqrt()
        .max(1e-9);
    out.iter_mut().for_each(|value| *value /= norm);
    Some(out)
}

pub fn embed(paths: &AppPaths, id: &str, texts: &[String]) -> Result<Vec<Vec<f32>>> {
    let log = crate::logging::Operation::start(paths, "provider", "embed", Some((id, texts)));
    let result = embed_inner(paths, id, texts);
    log.finish(&result);
    result
}

fn embed_inner(paths: &AppPaths, id: &str, texts: &[String]) -> Result<Vec<Vec<f32>>> {
    let (preset, model) = owner(paths, id, "embedding")?;
    super::consent::require(paths, id, super::consent::Purpose::Embedding)?;
    let mut vectors = Vec::with_capacity(texts.len());
    for batch in texts.chunks(32) {
        let found: Option<Vec<Vec<f32>>> = if preset.id == "huggingface" {
            let url = format!("{ROUTER}/hf-inference/models/{model}/pipeline/feature-extraction");
            let answer = fetch_json(paths, preset, &url, Some(&json!({ "inputs": batch })), MAKE)?;
            match answer.as_array() {
                Some(rows) if batch.len() == 1 && rows.first().is_some_and(Value::is_number) => {
                    vector(&answer).map(|one| vec![one])
                }
                Some(rows) => rows.iter().map(vector).collect(),
                None => None,
            }
        } else {
            let answer = fetch_json(
                paths,
                preset,
                "/embeddings",
                Some(&json!({ "model": model, "input": batch })),
                MAKE,
            )?;
            answer["data"].as_array().and_then(|rows| {
                let mut rows: Vec<&Value> = rows.iter().collect();
                rows.sort_by_key(|row| row["index"].as_u64().unwrap_or(0));
                rows.into_iter()
                    .map(|row| vector(&row["embedding"]))
                    .collect()
            })
        };
        match found {
            Some(found) if found.len() == batch.len() => vectors.extend(found),
            _ => return Err(Error::msg("embedding model returned no vector")),
        }
    }
    Ok(vectors)
}

/// Whether a hosted guard answers through the moderation endpoint.
/// Nemotron content safety models hide their categories unless the host turns them on,
/// and their category codes differ from the ones the app reads.
pub fn readable_guard(model: &str) -> bool {
    let name: String = model
        .rsplit('/')
        .next()
        .unwrap_or(model)
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    !(name.contains("nemotron") && name.contains("contentsafety"))
}

pub fn moderates(id: &str) -> bool {
    let Ok((_, provider, model)) = split_id(id) else {
        return false;
    };
    let lower = model.to_lowercase();
    lower.contains("moderation") || (provider == "nanogpt" && lower.contains("llama-guard"))
}

/// Asks a moderation endpoint and writes its answer the way a guard model would.
pub fn moderate(paths: &AppPaths, id: &str, input: &str) -> Result<String> {
    let (preset, model) = owner(paths, id, "guard")?;
    super::consent::require(paths, id, super::consent::Purpose::Guard)?;
    let ask = || {
        fetch_json(
            paths,
            preset,
            "/moderations",
            Some(&json!({ "model": model, "input": input })),
            MAKE,
        )
    };
    let parse = |answer: &Value| moderation_reply(answer.pointer("/results/0")?);
    if let Some(reply) = parse(&ask()?) {
        return Ok(reply);
    }
    parse(&ask()?).ok_or_else(|| Error::msg("the guard model did not answer safe or unsafe"))
}

// An invalid provider response is never an explicit uncertainty verdict.
fn moderation_reply(result: &Value) -> Option<String> {
    let flagged = result["flagged"].as_bool()?;
    let mut categories = Vec::new();
    if let Some(raw) = result.get("categories") {
        for (name, value) in raw.as_object()? {
            if value.as_bool()? {
                if !flagged {
                    return None;
                }
                categories.push(name.replace(['/', '_'], " "));
            }
        }
    }
    Some(if flagged {
        format!("unsafe\n{}", categories.join(","))
    } else {
        "safe".into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inconsistent_moderation_is_not_a_safe_or_uncertain_verdict() {
        for result in [
            json!({"flagged":false, "categories":{"sexual/minors":true}}),
            json!({"flagged":false, "categories":{"sexual":"unknown"}}),
            json!({"flagged":false, "categories":[]}),
        ] {
            assert!(moderation_reply(&result).is_none());
        }
    }

    #[test]
    fn helpers_shape_media() {
        assert_eq!(aspect(1024, 576), "16:9");
        assert_eq!(aspect(512, 512), "1:1");
        assert_eq!(pieces("one two three", 8), ["one two", "three"]);
        assert_eq!(pieces("abcdef", 3), ["abc", "def"]);
        let mut wav = b"RIFF\0\0\0\0WAVEJUNK\x02\0\0\0xxdata\x02\0\0\0ab".to_vec();
        let joined = join_wav(vec![wav.clone(), wav.clone()]).unwrap();
        assert_eq!(wav_data(&joined).unwrap().1, b"abab");
        assert_eq!(join_wav(vec![wav.clone()]).unwrap(), wav);
        wav.truncate(20);
        assert!(join_wav(vec![wav.clone(), wav]).is_err());
        assert_eq!(
            vector(&json!([[3.0, 0.0], [1.0, 0.0]])).unwrap(),
            [1.0, 0.0]
        );
        assert!(vector(&json!([])).is_none());
        assert!(decode("!!").is_err());
    }
}

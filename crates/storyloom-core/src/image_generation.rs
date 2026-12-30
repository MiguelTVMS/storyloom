//! The model and settings each image was generated with.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::hardware::DeviceKind;
use crate::image_prompts::ImagePrompts;
use crate::models::InstalledModel;
use crate::paths::AppPaths;
use crate::runners::InstalledRunner;
use crate::settings::Settings;
use crate::store;

const TEMPLATE_PREFIX: &str = "template.";
const MAX_SETTINGS: usize = 120;
const MAX_VALUE: usize = 40_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GenerationSetting {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ImageGeneration {
    pub model_id: String,
    pub model_name: String,
    pub runner: String,
    pub device: String,
    /// True when another computer generated the image.
    pub remote: bool,
    /// The name of that computer, when known.
    pub machine: String,
    /// The final prompt the image model received.
    pub prompt: String,
    pub settings: Vec<GenerationSetting>,
}

impl ImageGeneration {
    pub fn setting(&self, key: &str) -> Option<&str> {
        self.settings
            .iter()
            .find(|item| item.key == key)
            .map(|item| item.value.as_str())
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        if value.trim().is_empty() {
            return;
        }
        match self.settings.iter_mut().find(|item| item.key == key) {
            Some(item) => item.value = value,
            None => self.settings.push(GenerationSetting {
                key: key.into(),
                value,
            }),
        }
    }

    pub fn for_model(model: &InstalledModel, runner: &InstalledRunner, device: DeviceKind) -> Self {
        Self {
            model_id: model.id.clone(),
            model_name: model.name.clone(),
            runner: format!("{} {}", runner.name, runner.version).trim().into(),
            device: device_name(device).into(),
            ..Self::default()
        }
    }

    /// The values an image request asks for.
    pub fn requested(&mut self, settings: &Settings, negative: Option<&str>) {
        self.set("steps", settings.image_steps.to_string());
        self.set("guidance", settings.image_cfg.to_string());
        self.set("width", settings.image_width.to_string());
        self.set("height", settings.image_height.to_string());
        self.set("seed", settings.image_seed.to_string());
        self.set("negative_prompt", negative.unwrap_or("").trim());
    }

    /// Records the arguments handed to the runner. `mflux` arguments start with a Python launcher.
    pub fn launched(&mut self, args: &[String], prompt: &str, mflux: bool) {
        self.prompt = prompt.into();
        let mut index = 0;
        if mflux && args.len() > 3 {
            self.set("command", file_name(&args[3]));
            index = 4;
        }
        let mut references = 0;
        while index < args.len() {
            let flag = args[index].as_str();
            let value = args.get(index + 1).map(String::as_str).unwrap_or("");
            index += 2;
            let key = match flag {
                "-o" | "--output" | "-p" | "--prompt-file" => continue,
                "-m" | "--model" | "--diffusion-model" => "model_file",
                "--uncond-diffusion-model" => "uncond_transformer",
                "--llm" => "text_encoder",
                "--vae" => "vae",
                "--llm_vision" => "vision_projector",
                "-i" => "start_image",
                "--image-paths" => {
                    references += 1;
                    while index < args.len() && !args[index].starts_with("--") {
                        references += 1;
                        index += 1;
                    }
                    continue;
                }
                "--ref-image" => {
                    references += 1;
                    continue;
                }
                "--image" => {
                    self.set("start_image", file_name(value));
                    if let Some(keep) = args.get(index) {
                        self.set("start_image_keep", keep.as_str());
                        index += 1;
                    }
                    continue;
                }
                "--steps" => "steps",
                "--cfg-scale" => "guidance",
                "-W" | "--width" => "width",
                "-H" | "--height" => "height",
                "-s" | "--seed" => "seed",
                "--sampling-method" => "sampler",
                "--scheduler" => "scheduler",
                "--flow-shift" => "flow_shift",
                "--model-args" => "model_args",
                "--strength" => "strength",
                "-n" => "negative_prompt",
                "--backend" => "backend",
                "--base-model" => "base_model",
                other => other.trim_start_matches('-'),
            };
            let path = matches!(
                key,
                "model_file"
                    | "uncond_transformer"
                    | "text_encoder"
                    | "vae"
                    | "vision_projector"
                    | "start_image"
            );
            self.set(key, if path { file_name(value) } else { value.trim() });
        }
        if references > 0 {
            self.set("reference_images", references.to_string());
        }
        if self.setting("seed").is_none() {
            self.set("seed", "-1");
        }
    }

    /// Adds what the runner wrote into the image, such as a random seed it chose.
    pub fn merge_embedded(&mut self, embedded: &ImageGeneration) {
        if self.prompt.is_empty() {
            self.prompt = embedded.prompt.clone();
        }
        for item in &embedded.settings {
            let current = self.setting(&item.key);
            let random = item.key == "seed" && current.is_some_and(|seed| seed.starts_with('-'));
            if current.is_none() || random {
                self.set(&item.key, item.value.as_str());
            }
        }
    }

    /// Bounds details another computer sent.
    pub fn bounded(mut self) -> Self {
        let cut = |text: &mut String| {
            if let Some((at, _)) = text.char_indices().nth(MAX_VALUE) {
                text.truncate(at);
            }
        };
        for text in [
            &mut self.model_id,
            &mut self.model_name,
            &mut self.runner,
            &mut self.device,
            &mut self.prompt,
        ] {
            cut(text);
        }
        self.settings.truncate(MAX_SETTINGS);
        for item in &mut self.settings {
            cut(&mut item.key);
            cut(&mut item.value);
        }
        self
    }
}

pub fn device_name(device: DeviceKind) -> &'static str {
    match device {
        DeviceKind::Cpu => "cpu",
        DeviceKind::Gpu => "gpu",
    }
}

/// Adds the app-level image choices behind a request.
pub fn app_choices(
    generation: &mut ImageGeneration,
    request: &str,
    prompts: &ImagePrompts,
    adapt: bool,
) {
    let style = request
        .lines()
        .map(str::trim)
        .find(|line| {
            line.get(..10)
                .is_some_and(|start| start.eq_ignore_ascii_case("art style:"))
        })
        .map(|line| line[10..].trim())
        .unwrap_or("");
    generation.set("art_style", style);
    generation.set("adapt", adapt.to_string());
    let base = serde_json::to_value(ImagePrompts::default()).unwrap_or_default();
    let used = serde_json::to_value(prompts).unwrap_or_default();
    let mut edited = false;
    for (name, value) in used.as_object().into_iter().flatten() {
        let pairs = match value.as_object() {
            Some(traits) => traits
                .iter()
                .map(|(field, text)| (format!("{name}.{field}"), text, &base[name][field]))
                .collect::<Vec<_>>(),
            None => vec![(name.clone(), value, &base[name])],
        };
        for (field, text, fallback) in pairs {
            if text != fallback {
                edited = true;
                let text = text.as_str().unwrap_or("");
                generation
                    .settings
                    .retain(|item| item.key != format!("{TEMPLATE_PREFIX}{field}"));
                generation.settings.push(GenerationSetting {
                    key: format!("{TEMPLATE_PREFIX}{field}"),
                    value: text.into(),
                });
            }
        }
    }
    generation.set("templates", if edited { "edited" } else { "default" });
}

/// The file name of a path written on macOS, Linux, or Windows.
fn file_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
}

/// Reads the generation details stable-diffusion.cpp writes into PNG metadata.
pub fn embedded(path: &Path) -> Option<(ImageGeneration, String)> {
    let bytes = std::fs::read(path).ok()?;
    crate::image_mark::read(&bytes)?;
    let script = png_text(&bytes, b"dgl");
    let summary = png_text(&bytes, b"parameters");
    let mut found = ImageGeneration::default();
    let mut model_path = String::new();
    if let Some(script) = script {
        let mut vars = false;
        for line in script.lines().map(str::trim) {
            if line == "var {" {
                vars = true;
            } else if vars && line == "}" {
                vars = false;
            } else if vars {
                let Some((name, raw)) = line.split_once(" = ") else {
                    continue;
                };
                let value = serde_json::from_str::<String>(raw).unwrap_or_else(|_| raw.into());
                let key = match name {
                    "prompt" => {
                        found.prompt = value;
                        continue;
                    }
                    "model_path" => {
                        model_path = value.clone();
                        "model_file"
                    }
                    "text_path" | "llm_path" => "text_encoder",
                    "vae_path" => "vae",
                    "cfg_scale" => "guidance",
                    "method" => "sampler",
                    other => other,
                };
                let shown = if name.ends_with("_path") {
                    file_name(&value)
                } else {
                    value.as_str()
                };
                found.set(key, shown);
            } else if let Some((_, rest)) = line.split_once("vision_path = ") {
                let mut reader = serde_json::Deserializer::from_str(rest).into_iter::<String>();
                if let Some(Ok(vision)) = reader.next() {
                    found.set("vision_projector", file_name(&vision));
                }
            }
        }
    }
    if let Some(line) = summary.as_deref().and_then(|text| text.lines().last()) {
        for (name, value) in line.split(", ").filter_map(|part| part.split_once(": ")) {
            let key = match name {
                "Version" => {
                    found.runner = value.into();
                    continue;
                }
                "Size" => {
                    if let Some((width, height)) = value
                        .split_once('x')
                        .filter(|_| found.setting("width").is_none())
                    {
                        found.set("width", width);
                        found.set("height", height);
                    }
                    continue;
                }
                "Model" => "model_file",
                "VAE" => "vae",
                "Steps" => "steps",
                "Sampler" => "sampler",
                "CFG scale" => "guidance",
                "Seed" => "seed",
                "Eta" => "eta",
                "SDCPP Schedule" | "Schedule type" => "scheduler",
                other => other,
            };
            if found.setting(key).is_none() {
                found.set(key, value);
            }
        }
    }
    found.model_name = found.setting("model_file").unwrap_or("").into();
    (!found.settings.is_empty()).then_some((found, model_path))
}

fn png_text(bytes: &[u8], wanted: &[u8]) -> Option<String> {
    let mut rest = bytes.get(8..)?;
    while rest.len() >= 12 {
        let length = u32::from_be_bytes(rest[..4].try_into().ok()?) as usize;
        let kind = &rest[4..8];
        let data = rest.get(8..8usize.checked_add(length)?)?;
        rest = rest.get(12usize.checked_add(length)?..)?;
        if !matches!(kind, b"tEXt" | b"iTXt") {
            continue;
        }
        let Some(body) = data
            .strip_prefix(wanted)
            .and_then(|body| body.strip_prefix(b"\0"))
        else {
            continue;
        };
        if kind == b"tEXt" {
            return Some(String::from_utf8_lossy(body).into());
        }
        // iTXt: compression flag, method, language, translated keyword, text.
        if body.first() != Some(&0) {
            return None;
        }
        let text = body.get(2..)?.splitn(3, |byte| *byte == 0).nth(2)?;
        return Some(String::from_utf8_lossy(text).into());
    }
    None
}

fn table(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS image_generations (output_path TEXT PRIMARY KEY, generation TEXT NOT NULL);",
    )?;
    Ok(())
}

pub fn save(paths: &AppPaths, output: &Path, generation: &ImageGeneration) -> Result<()> {
    let conn = store::open(paths)?;
    table(&conn)?;
    conn.execute(
        "INSERT OR REPLACE INTO image_generations(output_path, generation) VALUES (?1, ?2)",
        params![output.to_string_lossy(), serde_json::to_string(generation)?],
    )?;
    Ok(())
}

pub(crate) fn load(conn: &Connection, output: &str) -> Result<Option<ImageGeneration>> {
    table(conn)?;
    let saved: Option<String> = conn
        .query_row(
            "SELECT generation FROM image_generations WHERE output_path = ?1",
            params![output],
            |row| row.get(0),
        )
        .optional()?;
    Ok(saved.and_then(|text| serde_json::from_str(&text).ok()))
}

pub fn find(paths: &AppPaths, output: &Path) -> Result<Option<ImageGeneration>> {
    load(&store::open(paths)?, &output.to_string_lossy())
}

/// Saved details, or those recovered from the metadata of an older generated image.
pub(crate) fn for_gallery(
    paths: &AppPaths,
    conn: &Connection,
    output: &str,
) -> Result<Option<ImageGeneration>> {
    if let Some(found) = load(conn, output)? {
        return Ok(Some(found));
    }
    let path = Path::new(output);
    let generated = path.parent() == Some(paths.outputs_dir().as_path())
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("image-"));
    let Some((mut found, model_path)) = generated.then(|| embedded(path)).flatten() else {
        return Ok(None);
    };
    found.remote = !model_path.is_empty() && !Path::new(&model_path).starts_with(&paths.home);
    conn.execute(
        "INSERT OR REPLACE INTO image_generations(output_path, generation) VALUES (?1, ?2)",
        params![output, serde_json::to_string(&found)?],
    )?;
    Ok(Some(found))
}

pub fn forget(paths: &AppPaths, output: &Path) -> Result<()> {
    let conn = store::open(paths)?;
    table(&conn)?;
    conn.execute(
        "DELETE FROM image_generations WHERE output_path = ?1",
        params![output.to_string_lossy()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        out.extend(kind);
        out.extend(data);
        out.extend([0; 4]);
    }

    fn png(texts: &[(&[u8], Vec<u8>)]) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, data) in texts {
            chunk(&mut out, kind, data);
        }
        chunk(&mut out, b"IEND", b"");
        crate::image_mark::marked(&out, false).unwrap().unwrap()
    }

    fn itxt(key: &str, text: &str) -> (&'static [u8], Vec<u8>) {
        (
            b"iTXt",
            [key.as_bytes(), b"\0\0\0\0\0", text.as_bytes()].concat(),
        )
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn records_runner_arguments() {
        let mut found = ImageGeneration::default();
        found.launched(
            &args(&[
                "--diffusion-model",
                "/m/a.gguf",
                "--uncond-diffusion-model",
                "/m/u.gguf",
                "--llm",
                "/m/t.gguf",
                "--vae",
                "C:\\m\\v.safetensors",
                "-p",
                "x",
                "-o",
                "/o.png",
                "--steps",
                "8",
                "--cfg-scale",
                "4",
                "-W",
                "512",
                "-H",
                "768",
                "-s",
                "7",
                "--sampling-method",
                "euler",
                "--ref-image",
                "/1.png",
                "--ref-image",
                "/2.png",
                "--llm_vision",
                "/m/p.gguf",
                "--scheduler",
                "simple",
                "--flow-shift",
                "3",
                "--model-args",
                "k=v",
                "-n",
                " ",
                "--backend",
                "cpu",
                "--clip-skip",
                "2",
            ]),
            "x",
            false,
        );
        assert_eq!(found.prompt, "x");
        for (key, value) in [
            ("model_file", "a.gguf"),
            ("uncond_transformer", "u.gguf"),
            ("text_encoder", "t.gguf"),
            ("vae", "v.safetensors"),
            ("steps", "8"),
            ("guidance", "4"),
            ("width", "512"),
            ("height", "768"),
            ("seed", "7"),
            ("sampler", "euler"),
            ("reference_images", "2"),
            ("vision_projector", "p.gguf"),
            ("scheduler", "simple"),
            ("flow_shift", "3"),
            ("model_args", "k=v"),
            ("backend", "cpu"),
            ("clip-skip", "2"),
        ] {
            assert_eq!(found.setting(key), Some(value), "{key}");
        }
        assert_eq!(found.setting("negative_prompt"), None);

        let mut started = ImageGeneration::default();
        started.launched(
            &args(&["-m", "/a", "-i", "/s.png", "--strength", "0.55"]),
            "x",
            false,
        );
        assert_eq!(started.setting("start_image"), Some("s.png"));
        assert_eq!(started.setting("strength"), Some("0.55"));

        let mut edit = ImageGeneration::default();
        edit.launched(
            &args(&[
                "-c",
                "code",
                "gpu",
                "/bin/mflux-edit",
                "--base-model",
                "flux",
                "--image-paths",
                "/1.png",
                "/2.png",
                "--output",
                "o",
            ]),
            "x",
            true,
        );
        assert_eq!(edit.setting("command"), Some("mflux-edit"));
        assert_eq!(edit.setting("base_model"), Some("flux"));
        assert_eq!(edit.setting("reference_images"), Some("2"));
        assert_eq!(edit.setting("seed"), Some("-1"));

        let mut kept = ImageGeneration::default();
        kept.launched(
            &args(&[
                "-c", "code", "gpu", "mflux", "--image", "/s.png", "0.45", "--steps", "4",
            ]),
            "x",
            true,
        );
        assert_eq!(kept.setting("start_image_keep"), Some("0.45"));
        assert_eq!(kept.setting("steps"), Some("4"));
        kept.launched(&args(&["--image", "/t.png"]), "x", false);
        assert_eq!(kept.setting("start_image"), Some("t.png"));
    }

    #[test]
    fn reads_image_metadata_of_older_and_new_images() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let output = paths.outputs_dir().join("image-1.png");
        let script = "var {\n    prompt = \"a\\nboat\"\n    model_path = \"C:\\\\pc\\\\m.gguf\"\n    text_path = \"/pc/t.gguf\"\n    vae_path = \"/pc/v\"\n    cfg_scale = 6.0\n    method = \"euler\"\n    seed = 11\n    bad\n}\nbase = load(text, vision_path = \"/pc/p.gguf\", x = 1)\ny = load(vision_path = none)";
        let summary = "a boat\nSteps: 9, Sampler: LCM, CFG scale: 2.0, Seed: 3, Eta: 0.0, Schedule type: karras, Size: 640x480, Model: other, VAE: other, Version: sd.cpp, Extra: 1";
        std::fs::write(
            &output,
            png(&[itxt("dgl", script), itxt("parameters", summary)]),
        )
        .unwrap();
        let conn = store::open(&paths).unwrap();
        let found = for_gallery(&paths, &conn, &output.to_string_lossy())
            .unwrap()
            .unwrap();
        assert_eq!(found.prompt, "a\nboat");
        assert_eq!(found.model_name, "m.gguf");
        assert_eq!(found.runner, "sd.cpp");
        assert!(found.remote);
        for (key, value) in [
            ("text_encoder", "t.gguf"),
            ("vae", "v"),
            ("guidance", "6.0"),
            ("sampler", "euler"),
            ("seed", "11"),
            ("vision_projector", "p.gguf"),
            ("steps", "9"),
            ("eta", "0.0"),
            ("scheduler", "karras"),
            ("width", "640"),
            ("height", "480"),
            ("Extra", "1"),
        ] {
            assert_eq!(found.setting(key), Some(value), "{key}");
        }
        assert_eq!(find(&paths, &output).unwrap(), Some(found.clone()));

        let mut generation = ImageGeneration::default();
        generation.set("seed", "-1");
        generation.set("steps", "4");
        generation.merge_embedded(&found);
        assert_eq!(generation.setting("seed"), Some("11"));
        assert_eq!(generation.setting("steps"), Some("4"));
        assert_eq!(generation.prompt, "a\nboat");
        generation.merge_embedded(&ImageGeneration::default());

        forget(&paths, &output).unwrap();
        let plain = paths.outputs_dir().join("image-2.png");
        let text = (
            b"tEXt".as_slice(),
            b"parameters\0Steps: 2, Size: odd".to_vec(),
        );
        let packed = (b"iTXt".as_slice(), b"dgl\0\x01\0\0\0zip".to_vec());
        std::fs::write(&plain, png(&[text, packed])).unwrap();
        let found = for_gallery(&paths, &conn, &plain.to_string_lossy())
            .unwrap()
            .unwrap();
        assert!(!found.remote);
        assert_eq!(found.setting("steps"), Some("2"));

        let empty = paths.outputs_dir().join("image-3.png");
        std::fs::write(&empty, png(&[])).unwrap();
        assert_eq!(
            for_gallery(&paths, &conn, &empty.to_string_lossy()).unwrap(),
            None
        );
        assert_eq!(png_text(&empty_bytes(), b"dgl"), None);
        std::fs::copy(&empty, paths.outputs_dir().join("gallery-1.png")).unwrap();
        assert_eq!(
            for_gallery(
                &paths,
                &conn,
                &paths.outputs_dir().join("gallery-1.png").to_string_lossy()
            )
            .unwrap(),
            None
        );
    }

    fn empty_bytes() -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        chunk(&mut out, b"IEND", b"");
        out
    }

    #[test]
    fn keeps_edited_templates_and_bounds_remote_details() {
        let mut found = ImageGeneration::default();
        app_choices(&mut found, "a harbor", &ImagePrompts::default(), false);
        assert_eq!(found.setting("templates"), Some("default"));
        assert_eq!(found.setting("adapt"), Some("false"));
        let mut prompts = ImagePrompts {
            photo_negative: String::new(),
            ..ImagePrompts::default()
        };
        prompts.traits.insert("age".into(), "aged {value}".into());
        app_choices(&mut found, "Art style: ink\nharbor", &prompts, true);
        assert_eq!(found.setting("templates"), Some("edited"));
        assert_eq!(found.setting("art_style"), Some("ink"));
        assert_eq!(found.setting("template.photo_negative"), Some(""));
        assert_eq!(found.setting("template.traits.age"), Some("aged {value}"));
        found.set("long", "x".repeat(MAX_VALUE + 5));
        assert_eq!(found.bounded().setting("long").unwrap().len(), MAX_VALUE);
        assert_eq!(device_name(DeviceKind::Cpu), "cpu");
    }
}

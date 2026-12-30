//! Checks that the macOS permission prompts match `core.permissions` in every locale.

use serde_json::Value;
use std::fs;
use std::path::Path;

const PROMPTS: [(&str, &str); 2] = [
    ("NSMicrophoneUsageDescription", "microphone"),
    ("NSLocalNetworkUsageDescription", "localNetwork"),
];

fn read_json(path: &Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// macOS matches plain English users through `en.lproj`.
fn region(locale: &str) -> &str {
    if locale == "en-US" {
        "en"
    } else {
        locale
    }
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn info_plist_problems(app: &Path, ui: &Path) -> Vec<String> {
    let manifest = read_json(&ui.join("locales/locales.json"));
    let config = read_json(&app.join("tauri.conf.json"));
    let plist = fs::read_to_string(app.join("Info.plist"))
        .unwrap_or_default()
        .replace("\r\n", "\n");
    let mut problems = Vec::new();
    for locale in manifest["locales"].as_array().into_iter().flatten() {
        let Some(id) = locale["id"].as_str() else {
            continue;
        };
        let folder = format!("{}.lproj", region(id));
        let source = format!("locales/{folder}/InfoPlist.strings");
        let catalog = read_json(&ui.join("locales").join(id).join("core.json"));
        let mut expected = String::new();
        for (key, name) in PROMPTS {
            let text = catalog["permissions"][name].as_str().unwrap_or_default();
            if text.is_empty() {
                problems.push(format!(
                    "[{id}] ui/locales/{id}/core.json: permissions.{name}: missing"
                ));
            }
            if manifest["default"].as_str() == Some(id)
                && !plist.contains(&format!("<key>{key}</key>\n  <string>{text}</string>"))
            {
                problems.push(format!(
                    "[{id}] src-tauri/Info.plist: {key}: differs from permissions.{name}"
                ));
            }
            expected.push_str(&format!("{} = {};\n", quoted(key), quoted(text)));
        }
        if fs::read_to_string(app.join(&source))
            .unwrap_or_default()
            .replace("\r\n", "\n")
            != expected
        {
            problems.push(format!(
                "[{id}] src-tauri/{source}: missing or differs from core.permissions"
            ));
        }
        if !plist.contains(&format!("<string>{}</string>", region(id))) {
            problems.push(format!(
                "[{id}] src-tauri/Info.plist: CFBundleLocalizations: {} is not listed",
                region(id)
            ));
        }
        let bundled = format!("Resources/{folder}/InfoPlist.strings");
        if config["bundle"]["macOS"]["files"][&bundled].as_str() != Some(source.as_str()) {
            problems.push(format!(
                "[{id}] src-tauri/tauri.conf.json: bundle.macOS.files: {bundled} is not bundled"
            ));
        }
    }
    problems
}

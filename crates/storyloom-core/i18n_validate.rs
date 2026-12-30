//! Checks that every shipped locale has a complete set of catalogs and pages.

use super::i18n_catalog::{constant_name, is_plural, source_keys, strings, CORE_NAMESPACES};
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::fs;
use std::path::Path;

const SOURCE: &str = "en-US";
const FORMS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

type Problems = Vec<String>;

/// Required and allowed plural forms for a locale the core can inflect.
pub fn plural_forms(locale: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    match locale {
        "en-US" => Some((&["one", "other"], &["one", "other"])),
        "pt-BR" => Some((&["one", "other"], &["one", "many", "other"])),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Place<'p> {
    locale: &'p str,
    file: &'p str,
}

impl Place<'_> {
    fn report(self, out: &mut Problems, path: &str, problem: &str) {
        let (locale, file) = (self.locale, self.file);
        if path.is_empty() {
            out.push(format!("[{locale}] {file}: {problem}"));
        } else {
            out.push(format!("[{locale}] {file}: {path}: {problem}"));
        }
    }
}

const MANIFEST: Place<'static> = Place {
    locale: "manifest",
    file: "ui/locales/locales.json",
};

struct Duplicates<'d> {
    path: String,
    out: &'d mut Vec<String>,
}

impl Duplicates<'_> {
    fn child(&mut self, key: &str) -> Duplicates<'_> {
        Duplicates {
            path: join(&self.path, key),
            out: self.out,
        }
    }
}

impl<'de> DeserializeSeed<'de> for Duplicates<'_> {
    type Value = ();
    fn deserialize<D: de::Deserializer<'de>>(self, input: D) -> Result<(), D::Error> {
        input.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Duplicates<'_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("JSON")
    }
    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<(), A::Error> {
        let mut index = 0;
        while seq
            .next_element_seed(self.child(&index.to_string()))?
            .is_some()
        {
            index += 1;
        }
        Ok(())
    }
    fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<(), A::Error> {
        let mut keys = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key.clone()) {
                self.out.push(join(&self.path, &key));
            }
            map.next_value_seed(self.child(&key))?;
        }
        Ok(())
    }
}

fn filled(text: &str) -> bool {
    !text.trim().is_empty()
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

fn placeholders<'t>(texts: impl IntoIterator<Item = &'t str>) -> BTreeSet<&'t str> {
    let mut found = BTreeSet::new();
    for text in texts {
        for (open, _) in text.match_indices('{') {
            let after = &text[open + 1..];
            let length = after
                .bytes()
                .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                .count();
            if length > 0 && after[length..].starts_with('}') {
                found.insert(&after[..length]);
            }
        }
    }
    found
}

fn plural_placeholders(entry: &Value) -> BTreeSet<&str> {
    placeholders(FORMS.iter().filter_map(|form| entry[*form].as_str()))
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::String(_) => "text",
        Value::Array(_) => "list",
        Value::Object(_) if is_plural(value) => "plural",
        Value::Object(_) => "group",
        _ => "invalid",
    }
}

fn inspect(node: &Value, at: Place, path: &str, out: &mut Problems) {
    match node {
        Value::String(text) => {
            if !filled(text) {
                at.report(out, path, "empty");
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                inspect(item, at, &join(path, &index.to_string()), out);
            }
        }
        Value::Object(map) if is_plural(node) => {
            let (required, allowed) = plural_forms(at.locale).unwrap_or((&["other"], &["other"]));
            if map["$plural"].as_str() == Some("") {
                at.report(out, path, "plural count name is empty");
            }
            for name in required {
                if !map.contains_key(*name) {
                    at.report(out, path, &format!("missing plural {name}"));
                }
            }
            for (name, item) in map.iter().filter(|(name, _)| *name != "$plural") {
                if !allowed.contains(&name.as_str()) {
                    at.report(out, path, &format!("unexpected plural {name}"));
                } else if !item.as_str().is_some_and(filled) {
                    at.report(out, &join(path, name), "empty");
                }
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                inspect(item, at, &join(path, key), out);
            }
        }
        _ => at.report(out, path, "unsupported value"),
    }
}

fn compare(base: &Value, other: &Value, at: Place, path: &str, out: &mut Problems) {
    if kind(base) != kind(other) {
        at.report(out, path, "type differs from en-US");
        return;
    }
    match (base, other) {
        (Value::String(a), Value::String(b)) => {
            if placeholders([a.as_str()]) != placeholders([b.as_str()]) {
                at.report(out, path, "placeholders differ from en-US");
            }
        }
        (Value::Object(_), Value::Object(_)) if is_plural(base) => {
            if base["$plural"] != other["$plural"] {
                at.report(out, path, "plural count differs from en-US");
            }
            if plural_placeholders(base) != plural_placeholders(other) {
                at.report(out, path, "placeholders differ from en-US");
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            for (index, item) in a.iter().enumerate() {
                let inner = join(path, &index.to_string());
                match b.get(index) {
                    Some(translated) => compare(item, translated, at, &inner, out),
                    None => at.report(out, &inner, "missing"),
                }
            }
            for index in a.len()..b.len() {
                at.report(out, &join(path, &index.to_string()), "not in en-US");
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, item) in a {
                let inner = join(path, key);
                match b.get(key) {
                    Some(translated) => compare(item, translated, at, &inner, out),
                    None => at.report(out, &inner, "missing"),
                }
            }
            for key in b.keys().filter(|key| !a.contains_key(*key)) {
                at.report(out, &join(path, key), "not in en-US");
            }
        }
        _ => {}
    }
}

fn load(root: &Path, at: Place, out: &mut Problems) -> Option<Value> {
    let text = fs::read_to_string(root.join(at.file.strip_prefix("ui/").unwrap_or(at.file)))
        .map_err(|_| at.report(out, "", "missing file"))
        .ok()?;
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        at.report(out, "", "invalid JSON");
        return None;
    };
    let mut repeated = Vec::new();
    let mut input = serde_json::Deserializer::from_str(&text);
    let _ = Duplicates {
        path: String::new(),
        out: &mut repeated,
    }
    .deserialize(&mut input);
    for key in repeated {
        at.report(out, &key, "duplicate key");
    }
    Some(value)
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn normalized(name: &str) -> String {
    name.trim().replace('_', "-").to_lowercase()
}

fn listed<'m>(manifest: &'m Value, list: &str, out: &mut Problems) -> Vec<&'m str> {
    let Some(items) = manifest[list].as_array() else {
        MANIFEST.report(out, list, "must be a list");
        return Vec::new();
    };
    let mut seen = HashSet::new();
    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let path = format!("{list}.{index}");
            match item.as_str() {
                Some(name) if !safe_name(name) => {
                    MANIFEST.report(out, &path, "invalid name");
                    None
                }
                Some(name) if !seen.insert(name) => {
                    MANIFEST.report(out, &path, &format!("repeated {name}"));
                    None
                }
                Some(name) => Some(name),
                None => {
                    MANIFEST.report(out, &path, "must be text");
                    None
                }
            }
        })
        .collect()
}

fn locale_ids<'m>(manifest: &'m Value, out: &mut Problems) -> Vec<&'m str> {
    let Some(locales) = manifest["locales"].as_array() else {
        MANIFEST.report(out, "locales", "must be a list");
        return Vec::new();
    };
    let mut names = HashSet::new();
    let mut ids = Vec::new();
    for (index, locale) in locales.iter().enumerate() {
        let Some(id) = locale["id"].as_str().filter(|id| safe_name(id)) else {
            MANIFEST.report(out, &format!("locales.{index}.id"), "invalid locale id");
            continue;
        };
        if !names.insert(normalized(id)) {
            MANIFEST.report(out, id, "repeated locale");
            continue;
        }
        ids.push(id);
        if !locale["name"].as_str().is_some_and(filled) {
            MANIFEST.report(out, id, "missing name");
        }
        if plural_forms(id).is_none() {
            MANIFEST.report(out, id, "no plural rule");
        }
        for alias in strings(&locale["aliases"]) {
            if !names.insert(normalized(alias)) {
                MANIFEST.report(out, alias, "repeated locale");
            }
        }
    }
    ids
}

fn stray_catalogs(root: &Path, ids: &[&str], namespaces: &[&str], out: &mut Problems) {
    let mut folders: Vec<_> = fs::read_dir(root.join("locales"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    for folder in folders {
        let file = format!("ui/locales/{folder}");
        if !ids.contains(&folder.as_str()) {
            let at = Place {
                locale: &folder,
                file: &file,
            };
            at.report(out, "", "unlisted locale folder");
            continue;
        }
        let mut files: Vec<_> = fs::read_dir(root.join("locales").join(&folder))
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        files.sort();
        for name in files {
            if let Some(stem) = name.strip_suffix(".json") {
                if !namespaces.contains(&stem) {
                    let file = format!("{file}/{name}");
                    let at = Place {
                        locale: &folder,
                        file: &file,
                    };
                    at.report(out, "", "unregistered namespace");
                }
            }
        }
    }
}

fn constants(english: &Value, at: Place, out: &mut Problems) {
    let mut seen = std::collections::HashMap::new();
    let mut joined = HashSet::new();
    let mut reported = HashSet::new();
    for key in source_keys(english) {
        if !joined.insert(key.join(".")) {
            at.report(out, &key.join("."), "ambiguous key path");
        }
        let mut name = Vec::new();
        for depth in 1..=key.len() {
            name.push(constant_name(&key[depth - 1]));
            let path = key[..depth].to_vec();
            let owner = seen.entry(name.clone()).or_insert_with(|| path.clone());
            if *owner != path && reported.insert(path.clone()) {
                at.report(
                    out,
                    &path.join("."),
                    "clashes with another generated Rust name",
                );
            }
        }
    }
}

fn slug(text: &str) -> String {
    let folded: String = text
        .to_lowercase()
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect();
    folded
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// The ids `helpHeadings` in `ui/help.js` gives a page.
fn headings(page: &str) -> Vec<String> {
    page.lines()
        .filter_map(|line| {
            let body = line.trim_start_matches('#');
            let level = line.len() - body.len();
            let raw = body.trim_start();
            if !(1..=3).contains(&level) || raw.len() == body.len() || body.trim_end().is_empty() {
                return None;
            }
            let raw = raw.trim();
            let tagged = raw
                .strip_suffix('}')
                .and_then(|rest| rest.rsplit_once("{#"));
            match tagged {
                Some((_, id))
                    if !id.is_empty()
                        && id
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') =>
                {
                    Some(id.to_owned())
                }
                _ => Some(slug(raw)),
            }
        })
        .collect()
}

fn page(root: &Path, at: Place, out: &mut Problems) -> Option<Vec<String>> {
    let path = root.join(at.file.strip_prefix("ui/").unwrap_or(at.file));
    match fs::read_to_string(path) {
        Ok(text) if filled(&text) => Some(headings(&text)),
        Ok(_) => {
            at.report(out, "", "empty page");
            None
        }
        Err(_) => {
            at.report(out, "", "missing page");
            None
        }
    }
}

fn compare_headings(english: &[String], other: &[String], at: Place, out: &mut Problems) {
    if english == other {
        return;
    }
    let before = out.len();
    for id in english.iter().filter(|id| !other.contains(id)) {
        at.report(out, &format!("#{id}"), "missing heading");
    }
    for id in other.iter().filter(|id| !english.contains(id)) {
        at.report(out, &format!("#{id}"), "heading not in en-US");
    }
    if out.len() == before {
        at.report(out, "", "heading order differs from en-US");
    }
}

/// Lists every problem in the locale catalogs under `root` (the `ui` folder).
pub fn validate(root: &Path) -> Problems {
    let mut out = Problems::new();
    let Some(manifest) = load(root, MANIFEST, &mut out) else {
        return out;
    };
    if manifest["default"] != SOURCE {
        MANIFEST.report(&mut out, "default", "must be en-US");
    }
    let ids = locale_ids(&manifest, &mut out);
    if !ids.contains(&SOURCE) {
        MANIFEST.report(&mut out, "locales", "en-US is not listed");
    }
    let namespaces = listed(&manifest, "namespaces", &mut out);
    let help = listed(&manifest, "help", &mut out);
    let reference = listed(&manifest, "reference", &mut out);
    stray_catalogs(root, &ids, &namespaces, &mut out);

    let mut present = Vec::new();
    for &id in &ids {
        if !namespaces.is_empty() && !root.join("locales").join(id).is_dir() {
            let file = format!("ui/locales/{id}");
            Place {
                locale: id,
                file: &file,
            }
            .report(&mut out, "", "missing locale folder");
        } else {
            present.push(id);
        }
    }

    for namespace in namespaces {
        let mut loaded = Vec::new();
        for &id in &present {
            let file = format!("ui/locales/{id}/{namespace}.json");
            let at = Place {
                locale: id,
                file: &file,
            };
            let Some(value) = load(root, at, &mut out) else {
                continue;
            };
            if kind(&value) != "group" {
                at.report(&mut out, "", "catalog must be an object");
                continue;
            }
            inspect(&value, at, "", &mut out);
            if id == SOURCE && CORE_NAMESPACES.contains(&namespace) {
                constants(&value, at, &mut out);
            }
            loaded.push((id, file, value));
        }
        if let Some((_, _, english)) = loaded.iter().find(|(id, ..)| *id == SOURCE) {
            for (id, file, value) in loaded.iter().filter(|(id, ..)| *id != SOURCE) {
                compare(english, value, Place { locale: id, file }, "", &mut out);
            }
        }
    }

    for (folder, pages) in [("help", help), ("reference", reference)] {
        for name in pages {
            let mut loaded = Vec::new();
            for &id in &ids {
                let file = format!("ui/{folder}/{id}/{name}.md");
                if let Some(found) = page(
                    root,
                    Place {
                        locale: id,
                        file: &file,
                    },
                    &mut out,
                ) {
                    loaded.push((id, file, found));
                }
            }
            if folder != "help" {
                continue;
            }
            if let Some((_, _, english)) = loaded.iter().find(|(id, ..)| *id == SOURCE) {
                for (id, file, found) in loaded.iter().filter(|(id, ..)| *id != SOURCE) {
                    compare_headings(english, found, Place { locale: id, file }, &mut out);
                }
            }
        }
    }
    out
}

pub fn summary(problems: &[String]) -> String {
    format!(
        "{} translation problem(s):\n  {}",
        problems.len(),
        problems.join("\n  ")
    )
}

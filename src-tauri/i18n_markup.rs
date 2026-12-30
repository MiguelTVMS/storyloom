//! Checks that `data-i18n*` attributes in the UI markup name English catalog entries.

use serde_json::Value;
use std::fs;
use std::path::Path;

const ATTRIBUTES: [&str; 4] = [
    "data-i18n",
    "data-i18n-aria",
    "data-i18n-placeholder",
    "data-i18n-title",
];

/// Attribute values are `app` keys, or `namespace.key` for another catalog the UI loads.
fn entry<'v>(node: &'v Value, path: &str) -> Option<&'v Value> {
    if let Some(items) = node.as_array() {
        let (head, rest) = path
            .split_once('.')
            .map_or((path, None), |(h, r)| (h, Some(r)));
        let item = items.get(head.parse::<usize>().ok()?)?;
        return rest.map_or(Some(item), |rest| entry(item, rest));
    }
    let map = node.as_object()?;
    if map.contains_key("$plural") {
        return None;
    }
    if let Some(found) = map.get(path) {
        return Some(found);
    }
    path.match_indices('.').find_map(|(at, _)| {
        map.get(&path[..at])
            .and_then(|next| entry(next, &path[at + 1..]))
    })
}

fn is_message(value: &Value) -> bool {
    value.is_string() || value.get("$plural").is_some()
}

fn attributes(markup: &str) -> Vec<(&str, &str)> {
    markup
        .match_indices("data-i18n")
        .filter_map(|(start, _)| {
            if start > 0 && !markup[..start].ends_with(char::is_whitespace) {
                return None;
            }
            let rest = &markup[start..];
            let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))?;
            let name = &rest[..end];
            let Some(value) = rest[end..].trim_start().strip_prefix('=') else {
                return Some((name, ""));
            };
            let value = value.trim_start();
            match value.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    let value = &value[1..];
                    Some((name, &value[..value.find(quote).unwrap_or(value.len())]))
                }
                _ => {
                    let stop = value
                        .find(|c: char| c.is_whitespace() || c == '>')
                        .unwrap_or(value.len());
                    Some((name, &value[..stop]))
                }
            }
        })
        .collect()
}

fn read(path: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

/// Lists the attributes whose value is not an English message.
pub fn markup_problems(ui: &Path, markup: &str) -> Vec<String> {
    let found = attributes(markup);
    if found.is_empty() {
        return Vec::new();
    }
    let locales = ui.join("locales");
    let manifest = read(&locales.join("locales.json")).unwrap_or_default();
    let catalogs: Vec<(String, Value)> = manifest["namespaces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        // The UI does not load the `core` catalog.
        .filter(|name| *name != "core")
        .filter_map(|name| {
            Some((
                name.to_owned(),
                read(&locales.join("en-US").join(format!("{name}.json")))?,
            ))
        })
        .collect();
    let unknown: Vec<String> = found
        .iter()
        .filter(|(name, _)| !ATTRIBUTES.contains(name))
        .map(|(name, key)| format!("[en-US] ui/index.html: {name}=\"{key}\": unknown attribute"))
        .collect();
    found
        .into_iter()
        .filter(|(_, key)| {
            !catalogs.iter().any(|(name, catalog)| {
                let has = |path: &str| entry(catalog, path).is_some_and(is_message);
                (name == "app" && has(key))
                    || key
                        .strip_prefix(name.as_str())
                        .and_then(|rest| rest.strip_prefix('.'))
                        .is_some_and(has)
            })
        })
        .filter(|(name, _)| ATTRIBUTES.contains(name))
        .map(|(name, key)| {
            format!("[en-US] ui/index.html: {name}=\"{key}\": no such English entry")
        })
        .chain(unknown)
        .collect()
}

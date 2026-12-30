//! Reads `ui/locales` for the build script and the catalog parity tests.

use serde_json::Value;
use std::fs;
use std::path::Path;

/// Namespaces the core embeds as static tables.
pub const CORE_NAMESPACES: [&str; 2] = ["core", "errors"];

pub fn read(path: &Path) -> Result<Value, String> {
    let source = fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
    serde_json::from_str(&source).map_err(|err| format!("{}: {err}", path.display()))
}

pub fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

pub fn is_plural(value: &Value) -> bool {
    value.get("$plural").is_some_and(Value::is_string)
}

fn literal(text: &str) -> String {
    format!("{text:?}")
}

fn node(value: &Value) -> String {
    match value {
        Value::String(text) => format!("Node::Text({})", literal(text)),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(node).collect();
            format!("Node::List(&[{}])", items.join(", "))
        }
        Value::Object(map) if is_plural(value) => {
            let forms: Vec<String> = map
                .iter()
                .filter(|(key, _)| key.as_str() != "$plural")
                .filter_map(|(key, form)| {
                    form.as_str()
                        .map(|form| format!("({}, {})", literal(key), literal(form)))
                })
                .collect();
            format!(
                "Node::Plural {{ count: {}, forms: &[{}] }}",
                literal(map["$plural"].as_str().unwrap_or_default()),
                forms.join(", ")
            )
        }
        Value::Object(map) => {
            let entries: Vec<String> = map
                .iter()
                .map(|(key, item)| format!("({}, {})", literal(key), node(item)))
                .collect();
            format!("Node::Group(&[{}])", entries.join(", "))
        }
        _ => "Node::Group(&[])".into(),
    }
}

/// The app catalog keys that name the parts of each static link.
pub fn link_keys(path: &Path) -> Result<Vec<String>, String> {
    let links = read(path)?;
    let mut keys: Vec<String> = links["links"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|link| strings(&link["label"]))
        .map(str::to_owned)
        .collect();
    keys.sort();
    keys.dedup();
    Ok(keys)
}

/// Follows a dotted path, matching the runtime lookup for keys that hold dots.
fn lookup<'v>(value: &'v Value, path: &str) -> Option<&'v Value> {
    let child = |key: &str| match value {
        Value::Object(map) if !is_plural(value) => map.get(key),
        Value::Array(items) if !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()) => {
            items.get(key.parse::<usize>().ok()?)
        }
        _ => None,
    };
    child(path).or_else(|| {
        path.match_indices('.')
            .find_map(|(at, _)| lookup(child(&path[..at])?, &path[at + 1..]))
    })
}

/// Renders the static locale list, core message tables, and the app labels links use.
pub fn generate(root: &Path, app_keys: &[String]) -> Result<String, String> {
    let manifest = read(&root.join("locales.json"))?;
    let locales = manifest["locales"]
        .as_array()
        .ok_or("locales.json: locales must be a list")?;
    let namespaces: Vec<&str> = strings(&manifest["namespaces"])
        .into_iter()
        .filter(|name| CORE_NAMESPACES.contains(name))
        .collect();

    let mut entries = Vec::new();
    let mut default = None;
    for (index, locale) in locales.iter().enumerate() {
        let id = locale["id"]
            .as_str()
            .ok_or("locales.json: locale without an id")?;
        if manifest["default"].as_str() == Some(id) {
            default = Some(index);
        }
        let aliases: Vec<String> = strings(&locale["aliases"])
            .into_iter()
            .map(literal)
            .collect();
        let mut tables = Vec::new();
        for name in &namespaces {
            let path = root.join(id).join(format!("{name}.json"));
            if path.exists() {
                tables.push(format!("({}, {})", literal(name), node(&read(&path)?)));
            }
        }
        let app = root.join(id).join("app.json");
        let is_default = manifest["default"].as_str() == Some(id);
        if !app_keys.is_empty() && (is_default || app.exists()) {
            let catalog = read(&app)?;
            let mut labels = Vec::new();
            for key in app_keys {
                match lookup(&catalog, key).and_then(Value::as_str) {
                    Some(text) => {
                        labels.push(format!("({}, Node::Text({}))", literal(key), literal(text)))
                    }
                    None if is_default => {
                        return Err(format!("{}: {key}: missing link label", app.display()));
                    }
                    None => {}
                }
            }
            tables.push(format!("(\"app\", Node::Group(&[{}]))", labels.join(", ")));
        }
        entries.push(format!(
            "LocaleInfo {{ id: {}, name: {}, aliases: &[{}], messages: Node::Group(&[{}]) }}",
            literal(id),
            literal(locale["name"].as_str().unwrap_or(id)),
            aliases.join(", "),
            tables.join(", ")
        ));
    }
    let default = default.ok_or("locales.json: default is not a listed locale")?;
    let source = locales[default]["id"].as_str().unwrap_or_default();
    let mut keys = String::new();
    for name in CORE_NAMESPACES {
        let path = root.join(source).join(format!("{name}.json"));
        let body = if namespaces.contains(&name) && path.exists() {
            key_items(&read(&path)?, name)
        } else {
            String::new()
        };
        keys.push_str(&format!("pub mod {name} {{\n{body}}}\n"));
    }
    Ok(format!(
        "pub(crate) static SHIPPED: Catalog<'static> = Catalog {{ default: {default}, locales: &[{}] }};\n\n/// Catalog keys for the messages the core embeds.\npub mod keys {{\n{keys}}}\n",
        entries.join(",\n"),
    ))
}

/// Renders the Help pages of every locale listed in `ui/locales/locales.json`.
/// `ui` is the `ui` folder. Pages that are absent are left out.
pub fn generate_help(ui: &Path) -> Result<String, String> {
    let manifest = read(&ui.join("locales/locales.json"))?;
    let locales = manifest["locales"]
        .as_array()
        .ok_or("locales.json: locales must be a list")?;
    let topics = strings(&manifest["help"]);
    let mut tables = Vec::new();
    for locale in locales {
        let id = locale["id"]
            .as_str()
            .ok_or("locales.json: locale without an id")?;
        let pages: Vec<String> = topics
            .iter()
            .filter_map(|topic| {
                let page = fs::read_to_string(ui.join("help").join(id).join(format!("{topic}.md")))
                    .ok()?;
                Some(format!("({}, {})", literal(topic), literal(&page)))
            })
            .collect();
        tables.push(format!("&[{}]", pages.join(",\n")));
    }
    let topics: Vec<String> = topics.into_iter().map(literal).collect();
    Ok(format!(
        "pub static HELP_TOPICS: &[&str] = &[{}];\n\nstatic HELP: [&[(&str, &str)]; {}] = [{}];\n",
        topics.join(", "),
        tables.len(),
        tables.join(",\n")
    ))
}

/// Splits a key into an upper-case Rust identifier.
pub fn constant_name(key: &str) -> String {
    let mut name = String::new();
    let mut previous = '_';
    for c in key.chars() {
        if c.is_ascii_alphanumeric() {
            if c.is_ascii_uppercase()
                && (previous.is_ascii_lowercase() || previous.is_ascii_digit())
            {
                name.push('_');
            }
            name.push(c.to_ascii_uppercase());
        } else if !name.ends_with('_') {
            name.push('_');
        }
        previous = c;
    }
    if name.is_empty() || !name.starts_with(|c: char| c.is_ascii_uppercase()) {
        name.insert_str(0, "K_");
    }
    name
}

fn children(value: &Value) -> Vec<(String, &Value)> {
    match value {
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| (index.to_string(), item))
            .collect(),
        Value::Object(map) if !is_plural(value) => {
            map.iter().map(|(key, item)| (key.clone(), item)).collect()
        }
        _ => Vec::new(),
    }
}

fn leaf(value: &Value) -> bool {
    value.is_string() || is_plural(value)
}

/// Paths to every message in a catalog.
pub fn source_keys(value: &Value) -> Vec<Vec<String>> {
    let mut paths = Vec::new();
    for (key, item) in children(value) {
        if leaf(item) {
            paths.push(vec![key]);
        } else {
            for mut path in source_keys(item) {
                path.insert(0, key.clone());
                paths.push(path);
            }
        }
    }
    paths
}

fn module_name(key: &str) -> String {
    let name = constant_name(key).to_lowercase();
    // Raw identifiers cover most keywords; these four cannot be raw.
    match name.as_str() {
        "crate" | "self" | "super" => format!("{name}_"),
        _ => format!("r#{name}"),
    }
}

fn key_items(value: &Value, prefix: &str) -> String {
    let mut items = String::new();
    for (key, item) in children(value) {
        let path = format!("{prefix}.{key}");
        if leaf(item) {
            items.push_str(&format!(
                "pub const {}: &str = {};\n",
                constant_name(&key),
                literal(&path)
            ));
        } else {
            items.push_str(&format!(
                "pub mod {} {{\n{}}}\n",
                module_name(&key),
                key_items(item, &path)
            ));
        }
    }
    items
}

use super::i18n_catalog as source;
use super::i18n_validate::{plural_forms, summary, validate};
use super::*;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

const FIXTURE: &str = include_str!("../../../ui/tests/fixtures/i18n.json");

fn ui() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui")
}

fn leak<T>(items: Vec<T>) -> &'static [T] {
    Box::leak(items.into_boxed_slice())
}

fn literal(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn owned(value: &Value) -> Node<'static> {
    match value {
        Value::String(text) => Node::Text(literal(text)),
        Value::Array(items) => Node::List(leak(items.iter().map(owned).collect())),
        Value::Object(map) if source::is_plural(value) => Node::Plural {
            count: literal(map["$plural"].as_str().unwrap()),
            forms: leak(
                map.iter()
                    .filter(|(key, _)| *key != "$plural")
                    .map(|(key, form)| (literal(key), literal(form.as_str().unwrap())))
                    .collect(),
            ),
        },
        Value::Object(map) => Node::Group(leak(
            map.iter()
                .map(|(key, item)| (literal(key), owned(item)))
                .collect(),
        )),
        _ => Node::Group(&[]),
    }
}

fn sample(catalogs: &Value) -> Catalog<'static> {
    let locales = SHIPPED
        .locales
        .iter()
        .map(|info| LocaleInfo {
            id: info.id,
            name: info.name,
            aliases: info.aliases,
            messages: owned(&catalogs[info.id]),
        })
        .collect();
    Catalog {
        default: SHIPPED.default,
        locales: leak(locales),
    }
}

fn field<'v>(case: &'v Value, name: &str) -> &'v str {
    case[name].as_str().unwrap_or("")
}

fn arg(value: &Value) -> Arg<'_> {
    match value {
        Value::String(text) => Arg::from(text.as_str()),
        other => Arg::from(other.as_f64().unwrap()),
    }
}

#[test]
fn english_is_the_default_locale() {
    let english = Locale::default();
    assert_eq!(english.id(), "en-US");
    assert_eq!(english.name(), "English (US)");
    assert_eq!(english.aliases(), ["en"]);
    assert_eq!(english.to_string(), "en-US");
    let ids: Vec<_> = Locale::all().map(Locale::id).collect();
    assert_eq!(ids, ["en-US", "pt-BR"]);
    assert_eq!(SHIPPED.info(Locale(99)).id, "en-US");
    assert_eq!(resolve("system", "ja-JP"), english);
    assert_eq!(text(english, "missing.key"), "missing.key");
    assert_eq!(
        format(english, "missing.{key}", &[("key", "x".into())]),
        "missing.x"
    );
}

#[test]
fn matches_the_shared_language_and_formatting_cases() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let catalog = sample(&fixture["catalogs"]);
    for case in fixture["parse"].as_array().unwrap() {
        let input = field(case, "input");
        assert_eq!(
            parse(input).map(Locale::id),
            case["locale"].as_str(),
            "{input}"
        );
    }
    for case in fixture["resolve"].as_array().unwrap() {
        let (stored, os) = (field(case, "stored"), field(case, "os"));
        assert_eq!(
            resolve(stored, os).id(),
            field(case, "locale"),
            "{stored}/{os}"
        );
    }
    let locale_of = |case: &Value| parse(field(case, "locale")).unwrap_or_default();
    for case in fixture["texts"].as_array().unwrap() {
        let key = field(case, "key");
        assert_eq!(
            catalog.text(locale_of(case), key),
            field(case, "text"),
            "{case}"
        );
    }
    for case in fixture["formats"].as_array().unwrap() {
        let args: Vec<_> = case["values"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, value)| (name.as_str(), arg(value)))
            .collect();
        let key = field(case, "key");
        assert_eq!(
            catalog.format(locale_of(case), key, &args),
            field(case, "text"),
            "{case}"
        );
    }
}

#[test]
fn arguments_accept_text_and_numbers() {
    let owned_text = String::from("a");
    assert_eq!(Arg::from(&owned_text), Arg::from("a"));
    assert_eq!(Arg::from(owned_text.clone()), Arg::from("a"));
    let numbers = [
        Arg::from(2i32),
        Arg::from(2i64),
        Arg::from(2u32),
        Arg::from(2u64),
        Arg::from(2usize),
        Arg::from(2.0f64),
    ];
    assert!(numbers.iter().all(|value| *value == Arg::Number(2.0)));
    assert_eq!(Arg::from(f64::INFINITY).count(), None);
    let negative_zero = decimal(-0.0);
    assert_eq!(grouped("en-US", &negative_zero), "-0");
}

#[test]
fn resolves_locales_without_aliases() {
    static SPANISH: Catalog<'static> = Catalog {
        default: 0,
        locales: &[
            LocaleInfo {
                id: "en-US",
                name: "English",
                aliases: &[],
                messages: Node::Group(&[]),
            },
            LocaleInfo {
                id: "es-ES",
                name: "Español",
                aliases: &[],
                messages: Node::Group(&[]),
            },
        ],
    };
    assert_eq!(SPANISH.parse("es"), None);
    assert_eq!(SPANISH.info(SPANISH.resolve("system", "es-MX")).id, "es-ES");
    assert_eq!(SPANISH.text(Locale(1), "core.x"), "core.x");
}

#[test]
fn incomplete_english_plurals_keep_the_key() {
    let catalogs = serde_json::json!({
        "en-US": { "core": { "p": { "$plural": "n", "one": "{n}" } } },
        "pt-BR": { "core": { "p": { "$plural": "n", "one": "{n}" } } }
    });
    let catalog = sample(&catalogs);
    assert_eq!(catalog.text(Locale(1), "core.p"), "core.p");
    assert_eq!(
        catalog.format(Locale(0), "core.p", &[("n", 2.into())]),
        "core.p"
    );
}

fn write(root: &Path, file: &str, content: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn generates_static_tables_for_core_namespaces() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "locales.json",
        r#"{"default":"en-US","locales":[{"id":"pt-BR"},{"id":"en-US","name":"English","aliases":["en"]}],"namespaces":["app","core","errors"]}"#,
    );
    write(root, "en-US/app.json", r#"{"ui":"Only UI"}"#);
    write(
        root,
        "en-US/core.json",
        r#"{"a":"Quote \"x\"","b":["y"],"c":{"$plural":"n","one":"1","other":"2"},"d":{"e":3}}"#,
    );
    let code = source::generate(root, &[]).unwrap();
    assert!(code.contains("default: 1"));
    assert!(code.contains(r#"name: "pt-BR", aliases: &[]"#));
    assert!(code.contains(r#"Node::Text("Quote \"x\"")"#));
    assert!(code.contains(r#"Node::List(&[Node::Text("y")])"#));
    assert!(code.contains(r#"Node::Plural { count: "n", forms: &[("one", "1"), ("other", "2")] }"#));
    assert!(code.contains(r#"("e", Node::Group(&[]))"#));
    assert!(!code.contains("Only UI"));
    assert!(code.contains(r#"pub const A: &str = "core.a";"#));
    assert!(code.contains(r#"pub mod r#b {"#));
    assert!(code.contains(r#"pub const K_0: &str = "core.b.0";"#));
    assert!(code.contains(r#"pub const C: &str = "core.c";"#));
    assert!(code.contains("pub mod errors {\n}"));
    assert!(source::generate(&ui().join("locales"), &[]).is_ok());

    for broken in [
        "{",
        r#"{"default":"en-US"}"#,
        r#"{"locales":[{}]}"#,
        r#"{"default":"en-US","locales":[{"id":"pt-BR"}]}"#,
    ] {
        write(root, "locales.json", broken);
        assert!(source::generate(root, &[]).is_err(), "{broken}");
    }
    assert!(source::generate(&root.join("absent"), &[]).is_err());
}

#[test]
fn embeds_the_app_labels_that_links_use() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "locales.json",
        r#"{"default":"en-US","locales":[{"id":"pt-BR"},{"id":"en-US"},{"id":"fr-FR"}],"namespaces":["app"]}"#,
    );
    write(
        root,
        "en-US/app.json",
        r#"{"ui":"Only UI","route.a":["Route"],"group":{"b":"Bee"}}"#,
    );
    write(root, "pt-BR/app.json", r#"{"ui":"Só UI"}"#);
    write(
        root,
        "links.json",
        r#"{"links":[{"label":["ui","route.a.0",{"text":"short"}]},{"label":["ui","group.b"]}]}"#,
    );
    let keys = source::link_keys(&root.join("links.json")).unwrap();
    assert_eq!(keys, ["group.b", "route.a.0", "ui"]);
    let code = source::generate(root, &keys).unwrap();
    assert!(code.contains(r#"("route.a.0", Node::Text("Route"))"#));
    assert!(code.contains(r#"("app", Node::Group(&[("ui", Node::Text("Só UI"))]))"#));
    for missing in ["nope", "group.c", "route.a", "route.a.x", "ui.b"] {
        assert!(
            source::generate(root, &[missing.to_owned()]).is_err(),
            "{missing}"
        );
    }
    assert!(source::link_keys(&root.join("absent.json")).is_err());

    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/link-catalog.json");
    for key in source::link_keys(&shipped).unwrap() {
        let full = format!("app.{key}");
        assert_ne!(text(Locale::default(), &full), full);
    }
}

#[test]
fn generated_key_names_are_rust_identifiers() {
    assert_eq!(source::constant_name("chatName"), "CHAT_NAME");
    assert_eq!(source::constant_name("api-key.2"), "API_KEY_2");
    assert_eq!(source::constant_name(""), "K_");
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "locales.json",
        r#"{"default":"en-US","locales":[{"id":"en-US"}],"namespaces":["errors"]}"#,
    );
    write(
        dir.path(),
        "en-US/errors.json",
        r#"{"self":{"type":{"x":"y"}}}"#,
    );
    let code = source::generate(dir.path(), &[]).unwrap();
    assert!(code.contains("pub mod self_ {"));
    assert!(code.contains("pub mod r#type {"));
}

const VALIDATION: &str = include_str!("../../../ui/tests/fixtures/i18n-validate.json");

fn folder_with(base: &Value, changes: &Value) -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let mut files = base.as_object().unwrap().clone();
    for (name, content) in changes.as_object().unwrap() {
        files.insert(name.clone(), content.clone());
    }
    for (name, content) in files {
        match content {
            Value::Null => {}
            Value::String(text) => write(dir.path(), &name, &text),
            other => write(dir.path(), &name, &other.to_string()),
        }
    }
    dir
}

#[test]
fn shipped_catalogs_match_in_every_locale() {
    assert_eq!(validate(&ui()), Vec::<String>::new());
    let manifest = source::read(&ui().join("locales/locales.json")).unwrap();
    for locale in Locale::all() {
        assert!(plural_forms(locale.id()).is_some());
        for namespace in source::CORE_NAMESPACES {
            let registered = source::strings(&manifest["namespaces"]).contains(&namespace);
            assert_eq!(
                SHIPPED.info(locale).messages.child(namespace).is_some(),
                registered
            );
        }
    }
}

#[test]
fn validation_reports_each_catalog_problem() {
    let fixture: Value = serde_json::from_str(VALIDATION).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let dir = folder_with(&fixture["base"], &case["files"]);
        let mut found = validate(dir.path());
        let mut expected: Vec<String> = source::strings(&case["problems"])
            .into_iter()
            .map(str::to_owned)
            .collect();
        found.sort();
        expected.sort();
        assert_eq!(found, expected, "{}", case["name"]);
    }
    let report = summary(&["one".into(), "two".into()]);
    assert_eq!(report, "2 translation problem(s):\n  one\n  two");
}

#[test]
fn validation_rejects_clashing_core_keys() {
    let fixture: Value = serde_json::from_str(VALIDATION).unwrap();
    let catalog = serde_json::json!({
        "chatName": "a", "chat_name": "b", "a.b": "c", "a": { "b": "d" },
        "few": { "$plural": "n", "one": "x", "other": "y" }
    });
    let dir = folder_with(
        &fixture["base"],
        &serde_json::json!({ "locales/en-US/core.json": catalog, "locales/pt-BR/core.json": catalog }),
    );
    let found = validate(dir.path());
    assert!(found.contains(&"[en-US] ui/locales/en-US/core.json: chatName: clashes with another generated Rust name".to_owned()) || found.contains(&"[en-US] ui/locales/en-US/core.json: chat_name: clashes with another generated Rust name".to_owned()), "{found:?}");
    assert!(
        found.contains(&"[en-US] ui/locales/en-US/core.json: a.b: ambiguous key path".to_owned()),
        "{found:?}"
    );
}

#[test]
fn embeds_every_help_page_from_the_manifest() {
    let manifest = source::read(&ui().join("locales/locales.json")).unwrap();
    assert_eq!(HELP_TOPICS, source::strings(&manifest["help"]));
    for locale in Locale::all() {
        let pages = help_pages(locale);
        assert_eq!(pages.len(), HELP_TOPICS.len());
        for ((topic, page), expected) in pages.iter().zip(HELP_TOPICS) {
            assert_eq!(topic, expected);
            let path = ui()
                .join("help")
                .join(locale.id())
                .join(format!("{topic}.md"));
            assert_eq!(*page, fs::read_to_string(path).unwrap());
        }
    }
}

#[test]
fn help_pages_fall_back_to_english_per_topic() {
    let english: Pages = &[("a", "English a"), ("b", "English b"), ("c", "English c")];
    let other: Pages = &[("a", "Other a"), ("b", "  "), ("d", "Only other d")];
    let topics = ["a", "b", "c", "d", "e"];
    let tables = [english, other];
    assert_eq!(
        pages_with_fallback(&topics, &tables, 1, 0),
        [
            ("a", "Other a"),
            ("b", "English b"),
            ("c", "English c"),
            ("d", "Only other d")
        ]
    );
    assert_eq!(pages_with_fallback(&topics, &tables, 0, 0), english);
    assert_eq!(pages_with_fallback(&topics, &tables, 5, 0), english);

    let dir = tempdir().unwrap();
    let root = dir.path();
    assert!(source::generate_help(root).is_err());
    write(root, "locales/locales.json", "{}");
    assert!(source::generate_help(root).is_err());
    write(root, "locales/locales.json", r#"{"locales":[{}]}"#);
    assert!(source::generate_help(root).is_err());
    write(
        root,
        "locales/locales.json",
        r#"{"locales":[{"id":"en-US"},{"id":"pt-BR"}],"help":["a","b"]}"#,
    );
    write(root, "help/en-US/a.md", "# A");
    write(root, "help/en-US/b.md", "# B");
    write(root, "help/pt-BR/a.md", "# Á");
    let code = source::generate_help(root).unwrap();
    assert!(code.contains(r#"pub static HELP_TOPICS: &[&str] = &["a", "b"];"#));
    assert!(code.contains("static HELP: [&[(&str, &str)]; 2]"));
    assert!(code.contains(r##"("b", "# B")"##));
    assert!(code.contains(r##"&[("a", "# Á")]"##));
}

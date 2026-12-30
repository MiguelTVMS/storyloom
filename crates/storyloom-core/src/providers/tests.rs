use std::io::{BufRead, BufReader, Read};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Instant;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::{RsaKeyPair, RSA_PKCS1_SHA256};
use tempfile::{tempdir, TempDir};

use super::*;
use crate::app::Runtime;
use crate::fetch::HttpDownloader;
use crate::generate::GenerateRequest;
use crate::hardware::SystemProbe;
use crate::i18n::{self, keys::core::oauth as pages};
use crate::runners::StdProcessRunner;
use crate::settings::{app_locale, Settings};
use crate::setups::ModelSetupDraft;

type Handler = dyn Fn(&Call) -> (u16, String) + Send + Sync;

#[derive(Clone)]
struct Call {
    method: String,
    path: String,
    headers: String,
    body: String,
}

impl Call {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }
    fn form(&self, key: &str) -> String {
        let url = reqwest::Url::parse(&format!("http://x/?{}", self.body)).unwrap();
        url.query_pairs()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.into_owned())
            .unwrap_or_default()
    }
}

struct Server {
    calls: Arc<Mutex<Vec<Call>>>,
    url: String,
}

impl Server {
    fn start(handler: impl Fn(&Call) -> (u16, String) + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let handler: Arc<Handler> = Arc::new(handler);
        let seen = calls.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (handler, seen) = (handler.clone(), seen.clone());
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut first = String::new();
                    reader.read_line(&mut first).unwrap();
                    let mut headers = String::new();
                    let mut length = 0;
                    loop {
                        let mut line = String::new();
                        reader.read_line(&mut line).unwrap();
                        if line.trim().is_empty() {
                            break;
                        }
                        if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                            length = value.trim().parse().unwrap();
                        }
                        headers.push_str(&line);
                    }
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    let mut parts = first.split_whitespace();
                    let call = Call {
                        method: parts.next().unwrap().into(),
                        path: parts.next().unwrap().into(),
                        headers,
                        body: String::from_utf8(body).unwrap(),
                    };
                    lock(&seen).push(call.clone());
                    let (status, answer) = handler(&call);
                    let mut stream = stream;
                    let _ = write!(stream, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len());
                });
            }
        });
        Self { calls, url }
    }

    fn last(&self) -> Call {
        lock(&self.calls).last().unwrap().clone()
    }

    fn find(&self, part: &str) -> Call {
        lock(&self.calls)
            .iter()
            .rev()
            .find(|call| call.path.contains(part))
            .unwrap()
            .clone()
    }
}

use super::consent::{desktop, DesktopAction, Purpose};

fn allow(paths: &AppPaths, id: &str, purpose: Purpose) {
    let id = id.to_owned();
    for grant in desktop(
        paths,
        DesktopAction::Review {
            id: id.clone(),
            purpose,
        },
    )
    .unwrap()
    {
        desktop(
            paths,
            DesktopAction::Allow {
                id: id.clone(),
                grant,
            },
        )
        .unwrap();
    }
}

struct Home {
    dir: TempDir,
    paths: AppPaths,
}

impl Home {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        Self { dir, paths }
    }

    fn serve(&self, handler: impl Fn(&Call) -> (u16, String) + Send + Sync + 'static) -> Server {
        let server = Server::start(handler);
        testing::edit(&self.paths, |sandbox| sandbox.server = server.url.clone());
        server
    }

    fn act(&self, value: Value) -> Result<Value> {
        act(&self.paths, serde_json::from_value(value).unwrap())
    }

    fn connect(&self, provider: &str, method: &str, fields: &[(&str, &str)]) -> Result<Value> {
        let fields: BTreeMap<String, String> = fields
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        self.act(
            json!({"action": "connect", "provider": provider, "method": method, "fields": fields}),
        )
    }

    fn choose(&self, id: &str, vision: bool) {
        allow(&self.paths, id, Purpose::Conversation);
        if vision {
            allow(&self.paths, id, Purpose::ImageRecognition);
        }
        self.act(json!({"action": "choose", "id": id, "name": "Chosen", "vision": vision, "context": 64000})).unwrap();
    }

    fn reply(&self, id: &str, image: Option<&Path>) -> Result<Reply> {
        let settings = adapt(&self.paths, Settings::default(), id);
        let mut seen = String::new();
        let reply = generate(
            &self.paths,
            if image.is_some() {
                Purpose::ImageRecognition
            } else {
                Purpose::Conversation
            },
            id,
            "Hello",
            &[],
            &settings,
            image,
            None,
            &|| false,
            &mut |chunk| {
                seen.push_str(chunk);
                Ok(())
            },
        )?;
        assert_eq!(seen, reply.text);
        Ok(reply)
    }

    // Generate a disposable client identity inside this test's temporary home.
    fn certificate(&self) -> PathBuf {
        let identity = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
        let pem = identity.cert.pem() + &identity.key_pair.serialize_pem();
        self.file("cert.pem", pem.as_bytes())
    }

    fn file(&self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, contents).unwrap();
        path
    }

    fn opened(&self) -> reqwest::Url {
        reqwest::Url::parse(testing::sandboxes(&self.paths).opened.last().unwrap()).unwrap()
    }

    fn settle(&self) -> Value {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let login = oauth::pending(&self.paths);
            if login["waiting"] != true {
                return login;
            }
            assert!(Instant::now() < end, "sign-in did not finish");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn param(url: &reqwest::Url, key: &str) -> String {
    url.query_pairs()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}

fn callback(url: &reqwest::Url, extra: &str) -> String {
    let target = [param(url, "callback_url"), param(url, "redirect_uri")].concat();
    reqwest::blocking::get(format!("{target}?state={}{extra}", param(url, "state")))
        .unwrap()
        .text()
        .unwrap()
}

fn ok(value: Value) -> (u16, String) {
    (200, value.to_string())
}

fn sse(events: &[Value]) -> (u16, String) {
    let mut body: String = events
        .iter()
        .map(|event| format!("data: {event}\n\n"))
        .collect();
    body.push_str(": keep-alive\n\ndata: nope\n\ndata: [DONE]\n\n");
    (200, body)
}

fn said(content: &str) -> (u16, String) {
    sse(&[json!({"choices": [{"delta": {"content": content}}]})])
}

fn models_answer() -> (u16, String) {
    ok(json!({"data": [{"id": "zeta"}, {"id": "alpha", "name": "Alpha", "context_length": 8000}]}))
}

fn provider(view: &Value, id: &str) -> Value {
    view["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == id)
        .unwrap()
        .clone()
}

fn runtime(paths: &AppPaths) -> Runtime {
    Runtime::with_parts(
        paths.clone(),
        Box::new(SystemProbe),
        Box::new(HttpDownloader),
        Box::new(StdProcessRunner),
    )
}

#[test]
fn credentials_stay_out_of_the_view() {
    let home = Home::new();
    let view = home
        .connect("groq", "api_key", &[("api_key", " gsk-secret ")])
        .unwrap();
    assert!(!view.to_string().contains("gsk-secret"));
    assert_eq!(provider(&view, "groq")["connected"], true);
    assert_eq!(
        connection(&home.paths, "groq").unwrap().get("api_key"),
        "gsk-secret"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(store_path(&home.paths))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
    assert!(home.connect("groq", "oauth", &[]).is_err());
    assert!(home.connect("groq", "api_key", &[]).is_err());
    assert!(home.connect("groq", "environment", &[]).is_err());
    assert!(home.connect("missing", "api_key", &[]).is_err());
    testing::edit(&home.paths, |sandbox| {
        sandbox
            .env
            .insert("HUGGING_FACE_HUB_TOKEN".into(), "hf_env".into());
    });
    let view = home.connect("huggingface", "environment", &[]).unwrap();
    assert_eq!(provider(&view, "huggingface")["environment_set"], true);
    let server = home.serve(|_| models_answer());
    home.act(json!({"action": "models", "provider": "huggingface"}))
        .unwrap();
    assert!(server.last().headers.contains("Bearer hf_env"));
    assert!(server
        .last()
        .path
        .starts_with("/router.huggingface.co/v1/models"));

    assert!(home.connect("huggingface", "hf_cli", &[]).is_err());
    let cache = home.dir.path().join(".cache/huggingface");
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("token"), "hf_cli\n").unwrap();
    home.connect("huggingface", "hf_cli", &[]).unwrap();
    home.act(json!({"action": "models", "provider": "huggingface"}))
        .unwrap();
    assert!(server.last().headers.contains("Bearer hf_cli"));

    home.choose("api:groq:llama", false);
    home.choose("api:groq:llama", true);
    assert_eq!(models(&home.paths).len(), 1);
    assert_eq!(
        model(&home.paths, "api:groq:llama").unwrap().format,
        ModelFormat::Vision
    );
    assert_eq!(statuses(&home.paths)[0].spec.filename, "Groq");
    assert_eq!(
        context_limit(&home.paths, "api:groq:llama")
            .unwrap()
            .recommended_context,
        Some(DEFAULT_CONTEXT)
    );
    home.act(json!({"action": "disconnect", "provider": "groq"}))
        .unwrap();
    assert_eq!(details(&home.paths).unwrap()[0]["connected"], false);
    home.act(json!({"action": "disconnect", "provider": "groq"}))
        .unwrap();
    assert!(home
        .act(json!({"action": "choose", "id": "api:groq:other"}))
        .is_err());
    assert!(home
        .act(json!({"action": "models", "provider": "groq"}))
        .is_err());
    assert!(split_id("api:groq").is_err());
    assert!(split_id("other").is_err());
    assert_eq!(ChoiceModel::default().owner_name(), "API");
    std::fs::write(store_path(&home.paths), "{").unwrap();
    assert!(load(&home.paths).is_err());
    std::fs::remove_file(store_path(&home.paths)).unwrap();
    std::fs::create_dir(store_path(&home.paths)).unwrap();
    assert!(load(&home.paths).is_err());
}

#[test]
fn custom_addresses_and_their_methods() {
    let home = Home::new();
    let server = home.serve(|call| {
        if call.path == "/token" {
            ok(json!({"access_token": "fresh", "refresh_token": "again", "expires_in": 3600}))
        } else {
            models_answer()
        }
    });
    let base = format!("{}/v1/", server.url);
    let connect = |method: &str, fields: Value| {
        home.act(json!({"action": "connect", "provider": "custom", "method": method, "base_url": base, "fields": fields}))
    };
    let list = || {
        home.act(json!({"action": "models", "provider": "custom"}))
            .unwrap()
    };
    for bad in [
        "nope",
        "ftp://host/v1",
        "http://user:pw@host/v1",
        "https://host/v1?key=1",
    ] {
        assert!(checked_url(bad).is_err(), "{bad}");
    }
    let view = connect("none", json!({})).unwrap();
    assert_eq!(
        provider(&view, "custom")["base_url"],
        format!("{}/v1", server.url)
    );
    assert_eq!(list()[0]["name"], "Alpha");
    assert!(!server.last().headers.contains("authorization"));
    assert!(connect("header", json!({"header_name": "bad name", "api_key": "k"})).is_err());
    let view = connect(
        "header",
        json!({"header_name": "x-api-key", "api_key": "hidden-key"}),
    )
    .unwrap();
    assert_eq!(
        provider(&view, "custom")["fields"]["header_name"],
        "x-api-key"
    );
    assert!(!view.to_string().contains("hidden-key"));
    list();
    assert!(server.last().headers.contains("x-api-key: hidden-key"));
    testing::edit(&home.paths, |sandbox| {
        sandbox.env.insert("MY_KEY".into(), "from-env".into());
    });
    connect("environment", json!({"variable": "MY_KEY"})).unwrap();
    list();
    assert!(server.last().headers.contains("Bearer from-env"));
    testing::edit(&home.paths, |sandbox| sandbox.env.clear());
    assert!(home
        .act(json!({"action": "models", "provider": "custom"}))
        .is_err());

    let token_url = format!("{}/token", server.url);
    connect(
        "client_credentials",
        json!({"token_url": token_url, "client_id": "c", "client_secret": "s", "scope": "x"}),
    )
    .unwrap();
    assert_eq!(server.last().form("scope"), "x");
    connect(
        "client_credentials",
        json!({"token_url": token_url, "client_id": "c", "client_secret": "s"}),
    )
    .unwrap();
    for scope in ["", "chat"] {
        connect("oauth", json!({"authorize_url": "https://id.example/auth", "token_url": token_url, "client_id": "c", "scope": scope})).unwrap();
        let url = home.opened();
        assert_eq!(param(&url, "scope"), scope);
        let wrong =
            reqwest::blocking::get(format!("{}?state=x&code=1", param(&url, "redirect_uri")))
                .unwrap()
                .text()
                .unwrap();
        let locale = app_locale(&home.paths);
        assert_eq!(wrong, i18n::text(locale, pages::UNRELATED));
        assert_eq!(
            callback(&url, "&code=abc"),
            i18n::text(locale, pages::SIGNED_IN)
        );
        assert!(home.settle().is_null());
        assert_eq!(server.last().form("grant_type"), "authorization_code");
    }
    update(&home.paths, |store| {
        store.connections.get_mut("custom").unwrap().expires_at = 1;
        Ok(())
    })
    .unwrap();
    list();
    assert_eq!(server.find("/token").form("grant_type"), "refresh_token");

    let cert = home.certificate();
    let cert = cert.to_str().unwrap();
    connect(
        "certificate",
        json!({"certificate_file": cert, "key_file": cert}),
    )
    .unwrap();
    list();
    let junk = home.file("junk", b"junk");
    let junk = junk.to_str().unwrap();
    assert!(connect(
        "certificate",
        json!({"certificate_file": junk, "key_file": junk})
    )
    .is_err());
    assert!(connect(
        "certificate",
        json!({"certificate_file": "/missing", "key_file": junk})
    )
    .is_err());
    assert!(connect(
        "certificate",
        json!({"certificate_file": cert, "key_file": "/missing"})
    )
    .is_err());
}

#[test]
fn filters_and_describes_provider_models() {
    let pick = |provider: &str, item: Value| api::choice(preset(provider).unwrap(), &item);
    assert!(pick("openai", json!({"id": "gpt-5"})).unwrap().vision);
    assert!(
        !pick("openai", json!({"id": "gpt-3.5-turbo"}))
            .unwrap()
            .vision
    );
    assert!(pick("openai", json!({"id": "text-embedding-3"})).is_none());
    assert!(pick("openai", json!({"id": "gpt-instruct"})).is_none());
    assert!(pick("together", json!({"id": "a", "type": "embedding"})).is_none());
    assert_eq!(
        pick(
            "together",
            json!({"id": "a/b", "type": "chat", "display_name": "AB", "context_length": 9})
        )
        .unwrap()
        .context,
        Some(9)
    );
    assert!(
        pick(
            "groq",
            json!({"id": "meta-llama/llama-4-scout", "context_window": 5})
        )
        .unwrap()
        .vision
    );
    assert!(pick("groq", json!({"id": "x", "active": false})).is_none());
    let router = pick("openrouter", json!({"id": "r", "name": "R", "architecture": {"input_modalities": ["text", "image"], "output_modalities": ["text"]}})).unwrap();
    assert!(router.vision);
    assert!(pick(
        "openrouter",
        json!({"id": "r", "architecture": {"output_modalities": ["image"]}})
    )
    .is_none());
    let venice = pick("venice", json!({"id": "v", "type": "text", "model_spec": {"name": "V", "capabilities": {"supportsVision": true}}})).unwrap();
    assert!(venice.vision && venice.name == "V");
    assert!(pick(
        "venice",
        json!({"id": "v", "model_spec": {"capabilities": {"supportsE2EE": true}}})
    )
    .is_none());
    assert!(
        pick(
            "nanogpt",
            json!({"id": "n", "capabilities": {"vision": true}})
        )
        .unwrap()
        .vision
    );
    assert!(pick("nanogpt", json!({"id": "n", "available": false})).is_none());
    let hf = pick("huggingface", json!({"id": "h", "architecture": {"input_modalities": ["text"]}, "providers": [{"context_length": 10}, {"context_length": 20}]})).unwrap();
    assert_eq!(hf.context, Some(20));
    assert!(
        pick("custom", json!({"id": "c", "input_modalities": ["image"]}))
            .unwrap()
            .vision
    );
    assert!(pick("custom", json!({})).is_none());
    let plan = pick("openai", json!({"slug": "gpt-6", "display_name": "GPT 6", "visibility": "list", "max_context_window": 7})).unwrap();
    assert!(plan.vision && plan.context == Some(7));
    assert!(pick("openai", json!({"slug": "x", "visibility": "hide"})).is_none());

    let home = Home::new();
    let server = home.serve(|call| {
        if call.path.contains("together") {
            ok(json!([{"id": "a/b", "type": "chat"}]))
        } else if call.path.contains("groq") {
            ok(json!({}))
        } else {
            models_answer()
        }
    });
    for id in ["venice", "nanogpt", "together"] {
        home.connect(id, "api_key", &[("api_key", "key1")]).unwrap();
        home.act(json!({"action": "models", "provider": id}))
            .unwrap();
    }
    server.find("api.venice.ai/api/v1/models?type=text");
    server.find("api.nano-gpt.com/api/v1/models?detailed=true");
    home.connect("groq", "api_key", &[("api_key", "key1")])
        .unwrap();
    assert!(home
        .act(json!({"action": "models", "provider": "groq"}))
        .is_err());
}

#[test]
fn desktop_grants_are_scoped_and_checked_before_dispatch() {
    let home = Home::new();
    let server = home.serve(|_| said("hello"));
    home.connect("openai", "api_key", &[("api_key", "key")])
        .unwrap();
    let id = "api:openai:plain";
    home.act(json!({"action":"choose","id":id,"vision":true}))
        .unwrap();
    let before = lock(&server.calls).len();
    assert!(home
        .reply(id, None)
        .unwrap_err()
        .to_string()
        .contains("permission required"));
    assert_eq!(lock(&server.calls).len(), before);
    allow(&home.paths, id, Purpose::Conversation);
    assert!(consent::require(&home.paths, "api:openai:other", Purpose::Conversation).is_ok());
    assert!(consent::require(&home.paths, "api:groq:other", Purpose::Conversation).is_err());
    for purpose in [
        Purpose::ImageRecognition,
        Purpose::ImageGeneration,
        Purpose::Embedding,
        Purpose::Guard,
        Purpose::Audio,
    ] {
        assert!(consent::require(&home.paths, id, purpose).is_err());
    }
    let grant = desktop(&home.paths, DesktopAction::List)
        .unwrap()
        .pop()
        .unwrap();
    desktop(&home.paths, DesktopAction::Revoke { grant }).unwrap();
    assert!(home.reply(id, None).is_err());
    assert_eq!(lock(&server.calls).len(), before);
    let custom = "api:custom:plain";
    let connect = |route: &str| {
        home.act(json!({"action":"connect","provider":"custom","method":"none","base_url":format!("{}/{route}",server.url),"fields":{}})).unwrap()
    };
    connect("v1");
    allow(&home.paths, custom, Purpose::Conversation);
    let stale = desktop(&home.paths, DesktopAction::List)
        .unwrap()
        .pop()
        .unwrap();
    connect("v2");
    assert!(consent::require(&home.paths, custom, Purpose::Conversation).is_err());
    assert!(desktop(
        &home.paths,
        DesktopAction::Allow {
            id: custom.into(),
            grant: stale
        }
    )
    .is_err());
}

#[test]
fn streams_chat_replies_with_each_providers_options() {
    let home = Home::new();
    let server = home.serve(|call| {
        let body = call.json();
        match text(&body, "/model") {
            "picky" if body.get("temperature").is_some() => (400, "{}".into()),
            "plain" => ok(json!({"choices": [{"message": {"content": "whole"}}]})),
            "denied" => (
                401,
                json!({"error": {"message": "bad key sk-12345"}}).to_string(),
            ),
            "broken" => sse(&[json!({"error": {"message": "overloaded"}})]),
            "empty" => sse(&[]),
            _ => said("Hi there"),
        }
    });
    for id in ["openai", "venice", "together"] {
        home.connect(id, "api_key", &[("api_key", "sk-12345")])
            .unwrap();
        home.choose(&format!("api:{id}:m"), true);
        assert_eq!(
            home.reply(&format!("api:{id}:m"), None).unwrap().text,
            "Hi there"
        );
        let body = server.last().json();
        match id {
            "openai" => {
                assert!(body.get("top_k").is_none());
                assert_eq!(body["max_completion_tokens"], DEFAULT_TOKENS);
            }
            "venice" => assert_eq!(
                body["venice_parameters"]["include_venice_system_prompt"],
                false
            ),
            _ => assert_eq!(body["max_tokens"], DEFAULT_TOKENS),
        }
    }
    let image = home.file("a.png", b"\x89PNG....");
    home.reply("api:venice:m", Some(&image)).unwrap();
    assert_eq!(
        server.last().json()["messages"][0]["content"][1]["type"],
        "image_url"
    );
    for (model_name, works) in [
        ("picky", true),
        ("plain", true),
        ("denied", false),
        ("broken", false),
        ("empty", false),
    ] {
        let id = format!("api:venice:{model_name}");
        home.choose(&id, false);
        let reply = home.reply(&id, None);
        assert_eq!(reply.is_ok(), works, "{model_name} {reply:?}");
        if let Err(error) = reply {
            assert!(!error.to_string().contains("sk-12345"));
        }
        assert!(home.reply(&id, Some(&image)).is_err());
    }
    for (bytes, mime) in [
        (&b"\xff\xd8"[..], "image/jpeg"),
        (b"GIF8", "image/gif"),
        (b"RIFF0000WEBP", "image/webp"),
    ] {
        assert_eq!(Image::read(&home.file("img", bytes)).unwrap().mime, mime);
    }
    assert!(Image::read(&home.file("img", b"text")).is_err());
    for status in [401, 402, 429, 500] {
        assert!(failure(status, "", &[]).to_string().starts_with("HTTP"));
    }
    let settings = Settings::default();
    let stopped = generate(
        &home.paths,
        Purpose::Conversation,
        "api:venice:m",
        "x",
        &[],
        &settings,
        None,
        None,
        &|| true,
        &mut |_| Ok(()),
    )
    .unwrap();
    assert!(stopped.stopped);
    home.act(json!({"action": "connect", "provider": "custom", "method": "none", "base_url": "http://127.0.0.1:1/v1"})).unwrap();
    home.choose("api:custom:m", false);
    assert!(home.reply("api:custom:m", None).is_err());
    assert!(read_json(
        quick().unwrap().get(format!(
            "{}/other",
            home.serve(|_| (200, String::new())).url
        )),
        &[]
    )
    .unwrap()
    .is_null());
    let html = home.serve(|_| (200, "<html>".into()));
    assert!(read_json(quick().unwrap().get(&html.url), &[]).is_err());
}

#[test]
fn helper_tools_run_through_providers() {
    let home = Home::new();
    let server = home.serve(|call| {
        let body = call.json();
        if body.get("tools").is_some() && body["model"] == "toolless" {
            return (400, "tools are unsupported".into());
        }
        if body.get("tools").is_some() {
            return sse(&[json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "1", "function": {"name": "status", "arguments": "{}"}}]}}]})]);
        }
        said("<tool_call>{\"name\": \"status\", \"arguments\": {}}</tool_call>")
    });
    home.connect("openrouter", "api_key", &[("api_key", "key1")])
        .unwrap();
    let runtime = runtime(&home.paths);
    let mut chat = ToolChat {
        messages: vec![
            json!({"role": "tool", "name": "status", "tool_call_id": "1", "content": "ok"}),
        ],
        tools: vec![json!({"type": "function"})],
        ..ToolChat::default()
    };
    for name in ["tooled", "toolless"] {
        let id = format!("api:openrouter:{name}");
        home.choose(&id, false);
        let reply = runtime
            .generate_tools(
                &id,
                runtime.settings().unwrap(),
                "help",
                &mut chat,
                &mut |_| Ok(()),
            )
            .unwrap();
        assert_eq!(reply.calls[0].name, "status");
    }
    assert_eq!(server.last().json()["messages"][0]["role"], "user");
    chat.tools.clear();
    let reply = runtime
        .generate_tools(
            "api:openrouter:tooled",
            runtime.settings().unwrap(),
            "help",
            &mut chat,
            &mut |_| Ok(()),
        )
        .unwrap();
    assert_eq!(reply.calls.len(), 1);
    assert!(server.last().json()["messages"][0].get("name").is_none());
}

#[test]
fn short_lived_tokens_are_renewed() {
    let home = Home::new();
    let issued = Arc::new(Mutex::new(0));
    let counter = issued.clone();
    let server = home.serve(move |call| {
        if call.path.ends_with("/oauth/token") {
            *lock(&counter) += 1;
            let count = *lock(&counter);
            ok(json!({"access_token": format!("t{count}"), "expires_at": now() + 3600}))
        } else if call.headers.contains("Bearer t1") || call.headers.contains("Bearer t3") {
            (401, String::new())
        } else if call.method == "GET" {
            models_answer()
        } else {
            said("ok")
        }
    });
    let file = home.file("jwt", b"jwt-token\n");
    let file = file.to_str().unwrap();
    home.connect(
        "openrouter",
        "workload",
        &[("token_file", file), ("federation_policy_id", "p")],
    )
    .unwrap();
    assert_eq!(server.last().form("subject_token"), "jwt-token");
    home.act(json!({"action": "models", "provider": "openrouter"}))
        .unwrap();
    home.connect(
        "openai",
        "workload",
        &[
            ("token_file", file),
            ("identity_provider_id", "i"),
            ("service_account_id", "s"),
        ],
    )
    .unwrap();
    home.choose("api:openai:gpt-5", true);
    assert_eq!(home.reply("api:openai:gpt-5", None).unwrap().text, "ok");
    assert_eq!(*lock(&issued), 4);
    assert!(home
        .connect(
            "openai",
            "workload",
            &[
                ("token_file", "/missing"),
                ("identity_provider_id", "i"),
                ("service_account_id", "s")
            ]
        )
        .is_err());

    let cert = home.certificate();
    let cert = cert.to_str().unwrap();
    home.connect(
        "openai",
        "x509",
        &[
            ("certificate_file", cert),
            ("key_file", cert),
            ("identity_provider_id", "i"),
            ("service_account_id", "s"),
        ],
    )
    .unwrap();
    server.find("mtls.auth.openai.com/oauth/token");
    home.reply("api:openai:gpt-5", None).unwrap();
    assert!(server.last().path.starts_with("/mtls.api.openai.com/v1/"));
    home.connect(
        "openai",
        "mtls",
        &[
            ("api_key", "sk-mtls"),
            ("certificate_file", cert),
            ("key_file", cert),
        ],
    )
    .unwrap();
    home.reply("api:openai:gpt-5", None).unwrap();
    assert!(server.last().headers.contains("Bearer sk-mtls"));

    home.connect(
        "huggingface",
        "token_exchange",
        &[
            ("client_id", "c"),
            ("client_secret", "s"),
            ("member_email", "a@b.c"),
        ],
    )
    .unwrap();
    assert_eq!(server.last().form("subject_token"), "a@b.c");
    assert!(server.last().headers.contains("Basic "));
    home.serve(|_| ok(json!({})));
    assert!(home
        .connect(
            "huggingface",
            "token_exchange",
            &[
                ("client_id", "c"),
                ("client_secret", "s"),
                ("member_email", "a@b.c")
            ]
        )
        .is_err());
}

#[test]
fn browser_and_device_sign_ins() {
    let home = Home::new();
    let polls = Arc::new(Mutex::new(0));
    let server = home.serve(move |call| match call.path.as_str() {
        path if path.ends_with("/auth/keys") => {
            if text(&call.json(), "/code") == "none" {
                ok(json!({}))
            } else {
                ok(json!({"key": "sk-oauth", "client_id": "ngpt"}))
            }
        }
        path if path.ends_with("cli-login/start") => ok(json!({"device_code": "d", "user_code": "AB", "verification_uri_complete": "https://nano-gpt.com/v", "interval": 2, "expires_in": 60})),
        path if path.ends_with("cli-login/poll") => {
            *lock(&polls) += 1;
            if *lock(&polls) == 1 { (202, "{}".into()) } else { ok(json!({"key": "sk-device"})) }
        }
        path if path.ends_with("/oauth/device") => ok(json!({"device_code": "d", "user_code": "CD", "verification_uri": "https://hf.co/oauth/device"})),
        path if path.ends_with("huggingface.co/oauth/token") => {
            *lock(&polls) += 1;
            match *lock(&polls) {
                3 => (400, json!({"error": "authorization_pending"}).to_string()),
                4 => (400, json!({"error": "slow_down"}).to_string()),
                _ => ok(json!({"access_token": "hf_oauth", "refresh_token": "r", "expires_in": 100})),
            }
        }
        _ => (200, String::new()),
    });
    for id in ["openrouter", "nanogpt"] {
        let view = home.connect(id, "oauth", &[]).unwrap();
        assert_eq!(view["login"]["waiting"], true);
        assert_eq!(param(&home.opened(), "code_challenge_method"), "S256");
        assert_eq!(
            callback(&home.opened(), "&code=good"),
            i18n::text(app_locale(&home.paths), pages::SIGNED_IN)
        );
        assert!(home.settle().is_null());
        assert_eq!(
            connection(&home.paths, id).unwrap().access_token,
            "sk-oauth"
        );
    }
    home.connect("openrouter", "oauth", &[]).unwrap();
    callback(&home.opened(), "&code=none");
    assert!(text(&home.settle(), "/error").contains("did not return"));
    home.connect("openrouter", "oauth", &[]).unwrap();
    callback(&home.opened(), "");
    assert!(text(&home.settle(), "/error").contains("no code"));
    Settings {
        language: "pt-BR".into(),
        ..Settings::load(&home.paths).unwrap()
    }
    .save(&home.paths)
    .unwrap();
    home.connect("openrouter", "oauth", &[]).unwrap();
    let cancelled = reqwest::blocking::get(format!(
        "{}?error=access_denied",
        param(&home.opened(), "callback_url")
    ))
    .unwrap();
    assert_eq!(
        cancelled.headers()["content-type"],
        "text/plain; charset=utf-8"
    );
    assert_eq!(cancelled.text().unwrap(), "O login foi cancelado.");
    assert!(text(&home.settle(), "/error").contains("cancelled"));
    home.connect("openrouter", "oauth", &[]).unwrap();
    assert!(home.act(json!({"action": "cancel_login"})).unwrap()["login"].is_null());

    assert_eq!(
        home.act(json!({"action": "disconnect", "provider": "nanogpt"}))
            .unwrap()["revoked"],
        true
    );
    assert_eq!(server.find("oauth/revoke").form("token"), "sk-oauth");
    home.connect("nanogpt", "device", &[]).unwrap();
    assert!(home.settle().is_null());
    assert_eq!(
        connection(&home.paths, "nanogpt").unwrap().access_token,
        "sk-device"
    );

    home.connect("huggingface", "device", &[("client_id", "app")])
        .unwrap();
    assert!(home.settle().is_null());
    assert_eq!(
        connection(&home.paths, "huggingface").unwrap().access_token,
        "hf_oauth"
    );
    home.act(json!({"action": "disconnect", "provider": "huggingface"}))
        .unwrap();
    assert_eq!(server.find("oauth/revoke").form("token"), "r");
    update(&home.paths, |store| {
        store.connections.insert(
            "huggingface".into(),
            Connection {
                method: "oauth".into(),
                access_token: "only".into(),
                ..Connection::default()
            },
        );
        Ok(())
    })
    .unwrap();
    home.connect("huggingface", "api_key", &[("api_key", "hf_x1")])
        .unwrap();
    assert_eq!(server.find("oauth/revoke").form("token"), "only");
    home.connect("huggingface", "oauth", &[("client_id", "app")])
        .unwrap();
    assert!(param(&home.opened(), "scope").contains("inference-api"));
    callback(&home.opened(), "&code=c");
    assert!(home.settle().is_null());

    home.serve(|call| {
        if call.path.ends_with("/start") {
            ok(json!({"device_code": "d", "verification_uri_complete": "https://nano-gpt.com/v"}))
        } else {
            (410, "{}".into())
        }
    });
    home.connect("nanogpt", "device", &[]).unwrap();
    assert!(text(&home.settle(), "/error").contains("expired"));
    home.serve(|call| {
        if call.path.ends_with("/start") {
            ok(json!({"device_code": "d", "verification_uri_complete": "https://nano-gpt.com/v", "expires_in": 0}))
        } else {
            (202, "{}".into())
        }
    });
    home.connect("nanogpt", "device", &[]).unwrap();
    assert!(text(&home.settle(), "/error").contains("timed out"));
    home.serve(|_| ok(json!({})));
    assert!(home.connect("nanogpt", "device", &[]).is_err());
}

fn jwt(key: &RsaKeyPair, alg: &str, kid: &str, claims: &Value) -> String {
    let head = URL_SAFE_NO_PAD.encode(json!({"alg": alg, "kid": kid}).to_string());
    let body = URL_SAFE_NO_PAD.encode(claims.to_string());
    let signed = format!("{head}.{body}");
    let mut signature = vec![0; key.public().modulus_len()];
    key.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        signed.as_bytes(),
        &mut signature,
    )
    .unwrap();
    format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature))
}

#[test]
fn chatgpt_sign_in_uses_the_responses_api() {
    use rsa::{pkcs8::EncodePrivateKey, traits::PublicKeyParts, Generate};
    // Keep the mock issuer's signing key in memory and serve only its public fields.
    let issuer = rsa::PrivateKey::generate();
    let public = issuer.to_public_key();
    let jwks = json!({"keys": [{"kid": "k", "n": URL_SAFE_NO_PAD.encode(public.n_bytes()), "e": URL_SAFE_NO_PAD.encode(public.e_bytes())}]});
    let key = RsaKeyPair::from_pkcs8(issuer.to_pkcs8_der().unwrap().as_bytes()).unwrap();
    let home = Home::new();
    let nonce = Arc::new(Mutex::new(String::new()));
    let shared = nonce.clone();
    let mode = Arc::new(Mutex::new("fine"));
    let modes = mode.clone();
    let server = home.serve(move |call| {
        let mode = *lock(&modes);
        let path = call.path.as_str();
        if path.ends_with("openid-configuration") {
            ok(json!({
                "issuer": "https://auth.openai.com",
                "jwks_uri": "https://auth.openai.com/jwks",
                "revocation_endpoint": "https://auth.openai.com/revoke",
            }))
        } else if path.ends_with("/jwks") {
            ok(jwks.clone())
        } else if path.ends_with("/oauth/token") {
            if call.form("grant_type") == "refresh_token" {
                return ok(json!({"access_token": "second", "refresh_token": "r2", "expires_in": 3600}));
            }
            let claims = json!({
                "iss": "https://auth.openai.com", "aud": ["oaiapp_1"], "exp": now() + 600,
                "nonce": *lock(&shared), "email": "me@example.com",
            });
            let mut forged = jwt(&key, "RS256", "k", &claims);
            let end = forged.rfind('.').unwrap() + 1;
            forged.replace_range(end.., &URL_SAFE_NO_PAD.encode(vec![0_u8; key.public().modulus_len()]));
            let token = match mode {
                "shape" => "abc".to_string(),
                "alg" => jwt(&key, "none", "k", &claims),
                "kid" => jwt(&key, "RS256", "z", &claims),
                "forged" => forged,
                "parts" => "!!.!!.!!".to_string(),
                "claims" => jwt(&key, "RS256", "k", &json!({})),
                _ => jwt(&key, "RS256", "k", &claims),
            };
            let scope = if mode == "scope" { "openid" } else { "openid chatgpt.tokens.use.direct" };
            ok(json!({"access_token": "plan", "refresh_token": "r1", "id_token": token, "expires_in": 3600, "scope": scope}))
        } else if path.ends_with("/revoke") {
            (if mode == "stuck" { 500 } else { 200 }, String::new())
        } else if path.ends_with("/models") {
            ok(json!({"models": [{"slug": "z", "visibility": "list"}, {"slug": "a", "visibility": "list"}]}))
        } else {
            let model = text(&call.json(), "/model").to_string();
            let delta = json!({"type": "response.output_text.delta", "delta": "Hello"});
            match model.as_str() {
                "failed" => sse(&[json!({"type": "response.failed", "response": {"error": {"code": "limit"}}})]),
                "error" => sse(&[json!({"type": "error"})]),
                "cut" => sse(&[delta]),
                _ => sse(&[json!({"type": "response.created"}), delta, json!({"type": "response.completed"})]),
            }
        }
    });
    for bad in ["scope", "shape", "alg", "kid", "forged", "parts", "claims"] {
        *lock(&mode) = bad;
        home.connect("openai", "oauth", &[]).unwrap();
        let url = home.opened();
        *lock(&nonce) = param(&url, "nonce");
        callback(&url, "&code=c&client_id=oaiapp_1");
        assert!(!text(&home.settle(), "/error").is_empty(), "{bad}");
    }
    *lock(&mode) = "fine";
    home.connect("openai", "oauth", &[]).unwrap();
    callback(&home.opened(), "&code=c&client_id=other");
    assert!(text(&home.settle(), "/error").contains("different"));
    std::fs::remove_file(store_path(&home.paths)).unwrap();
    home.connect("openai", "oauth", &[]).unwrap();
    let url = home.opened();
    assert_eq!(param(&url, "client_id"), "dynamic_agent_client");
    assert!(param(&url, "ext_agent_host_id").starts_with("urn:uuid:"));
    callback(&url, "&code=c");
    assert!(text(&home.settle(), "/error").contains("registering"));
    for _ in 0..2 {
        home.connect("openai", "oauth", &[]).unwrap();
        let url = home.opened();
        *lock(&nonce) = param(&url, "nonce");
        callback(&url, "&code=c&client_id=oaiapp_1");
        assert!(home.settle().is_null());
    }
    let url = home.opened();
    assert_eq!(param(&url, "client_id"), "oaiapp_1");
    assert!(!param(&url, "id_token_hint").is_empty());
    let view = status(&home.paths).unwrap();
    assert_eq!(provider(&view, "openai")["account"], "me@example.com");
    assert_eq!(provider(&view, "openai")["sampling"], json!([]));
    assert!(!view.to_string().contains("r1"));

    let listed = home
        .act(json!({"action": "models", "provider": "openai"}))
        .unwrap();
    assert_eq!(listed[0]["model"], "z");
    update(&home.paths, |store| {
        store.connections.get_mut("openai").unwrap().expires_at = 1;
        Ok(())
    })
    .unwrap();
    home.choose("api:openai:z", true);
    let settings = Settings::default();
    let turns = [
        ChatTurn {
            role: "system".into(),
            content: "Be Mara.".into(),
        },
        ChatTurn {
            role: "user".into(),
            content: "Hi".into(),
        },
    ];
    let reply = generate(
        &home.paths,
        Purpose::Conversation,
        "api:openai:z",
        "Hi",
        &turns,
        &settings,
        None,
        None,
        &|| false,
        &mut |_| Ok(()),
    )
    .unwrap();
    assert_eq!(reply.text, "Hello");
    let sent = server.last();
    assert!(sent.path.ends_with("/v1/responses") && sent.headers.contains("Bearer second"));
    assert_eq!(sent.json()["instructions"], "Be Mara.");
    assert_eq!(sent.json()["store"], false);
    assert!(sent.json().get("temperature").is_none());
    let image = home.file("i.png", b"\x89PNG");
    home.reply("api:openai:z", Some(&image)).unwrap();
    assert_eq!(
        server.last().json()["input"][0]["content"][1]["type"],
        "input_image"
    );
    for bad in ["failed", "error", "cut"] {
        home.choose(&format!("api:openai:{bad}"), false);
        assert!(home.reply(&format!("api:openai:{bad}"), None).is_err());
    }
    *lock(&mode) = "stuck";
    let view = home
        .act(json!({"action": "disconnect", "provider": "openai"}))
        .unwrap();
    assert_eq!(view["revoked"], false);
    assert_eq!(provider(&view, "openai")["connected"], false);
    assert_eq!(
        load(&home.paths).unwrap().connections["openai"].client_id,
        "oaiapp_1"
    );
}

const BASE_KEY: &str = "0x4646464646464646464646464646464646464646464646464646464646464646";

#[test]
fn venice_wallets_sign_requests() {
    let base = wallet::Wallet::read("x402_base", BASE_KEY).unwrap();
    assert_eq!(base.address(), "0x9d8A62f656a8d1615C1294fd71e9CFb3E4855A4F");
    let proof: Value = serde_json::from_slice(
        &STANDARD
            .decode(base.proof("https://api.venice.ai/x").unwrap())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(proof["type"], "eip191");
    assert_eq!(text(&proof, "/signature").len(), 132);
    assert_eq!(wallet::iso_time(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(wallet::iso_time(951_827_696), "2000-02-29T12:34:56.000Z");
    let seed =
        "49W385L4rePHy6PAaQUovbD2aacgN4HsKXSMeUzRg4fmwXszN91JuMFrQRj3vMDpZuRF3ZknQBuRBoWQJEfXstMw"
            .to_string();
    assert!(wallet::Wallet::read("x402_solana", &"1".repeat(32)).is_ok());
    let solana = wallet::Wallet::read("x402_solana", &seed).unwrap();
    assert_eq!(
        solana.address(),
        "FVen3X669xLzsi6N2V91DoiyzHzg1uAgqiT8jZ9nS96Z"
    );
    for bad in ["zz", "abc", "0x00", "éé"] {
        assert!(wallet::Wallet::read("x402_base", bad).is_err());
    }
    assert!(wallet::Wallet::read("x402_solana", "0OIl").is_err());
    let listed = serde_json::to_string(&vec![7_u8; 64]).unwrap();
    assert!(wallet::Wallet::read("x402_solana", &listed).is_ok());

    let home = Home::new();
    let server = home.serve(|call| {
        if !call.path.contains("generate_web3_key") {
            return said("gm");
        }
        let odd = call.path.contains("address=0x7E5F") || call.body.contains("0x7E5F");
        if call.method == "GET" {
            let message = "Venice API key request\n\nKey type: INFERENCE";
            ok(json!({"data": {"token": "tok", "message": message}}))
        } else if odd {
            ok(json!({"data": {}}))
        } else {
            ok(json!({"data": {"apiKey": "minted"}}))
        }
    });
    for (method, key) in [("x402_base", BASE_KEY), ("x402_solana", seed.as_str())] {
        let view = home
            .connect("venice", method, &[("wallet_key", key)])
            .unwrap();
        assert!(!text(&provider(&view, "venice"), "/account").is_empty());
        home.choose("api:venice:m", false);
        assert_eq!(home.reply("api:venice:m", None).unwrap().text, "gm");
        assert!(server
            .last()
            .headers
            .to_lowercase()
            .contains("sign-in-with-x:"));
    }
    home.connect("venice", "staked_wallet", &[("wallet_key", BASE_KEY)])
        .unwrap();
    let saved = connection(&home.paths, "venice").unwrap();
    assert!(saved.values.is_empty() && saved.access_token == "minted");
    home.reply("api:venice:m", None).unwrap();
    assert!(server.last().headers.contains("Bearer minted"));
    let one = format!("{:064x}", 1);
    assert!(home
        .connect("venice", "staked_wallet", &[("wallet_key", &one)])
        .is_err());
    home.serve(|_| ok(json!({"data": {"token": "t", "message": "transfer funds"}})));
    assert!(home
        .connect("venice", "staked_wallet", &[("wallet_key", BASE_KEY)])
        .is_err());
}

#[cfg(unix)]
fn install_tools(home: &Home) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = home.dir.path().join("bin");
    std::fs::create_dir_all(&dir).unwrap();
    let python = ["/usr/bin/python3", "/usr/local/bin/python3"]
        .into_iter()
        .find(|path| Path::new(path).exists())
        .unwrap();
    let script = include_str!("fixtures/fake-cli.py")
        .replace("#!/usr/bin/env python3", &format!("#!{python}"));
    for tool in cli::TOOLS {
        let path = dir.join(tool.binary);
        std::fs::write(&path, &script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    testing::edit(&home.paths, |sandbox| sandbox.cli_dir = Some(dir.clone()));
    dir
}

#[cfg(unix)]
#[test]
fn command_line_tools_are_found_and_used() {
    let home = Home::new();
    let none = home.act(json!({"action": "clis"})).unwrap();
    assert!(none
        .as_array()
        .unwrap()
        .iter()
        .all(|tool| tool["found"] == false));
    assert!(home
        .act(json!({"action": "cli_models", "tool": "claude"}))
        .is_err());
    assert!(cli::tool("other").is_err());
    let dir = install_tools(&home);
    let mode = |value: &str| std::fs::write(dir.join("mode"), value).unwrap();
    let found = home.act(json!({"action": "clis"})).unwrap();
    for tool in found.as_array().unwrap() {
        assert_eq!(tool["logged_in"], true);
        assert_eq!(tool["acp"], tool["id"] == "grok");
    }
    mode("signed-out");
    assert!(cli::detect(&home.paths).iter().all(|tool| !tool.logged_in));
    home.choose("cli:grok:grok-1", true);
    assert!(home
        .reply("cli:grok:grok-1", None)
        .unwrap_err()
        .to_string()
        .contains("sign in"));
    mode("");

    home.act(json!({"action": "cli_login", "tool": "claude"}))
        .unwrap();
    mode("hang");
    cli::login(&home.paths, "codex").unwrap();
    mode("");
    cli::login(&home.paths, "codex").unwrap();
    std::thread::sleep(Duration::from_millis(600));

    let image = home.file("a.png", b"\x89PNG");
    let settings = Settings::default();
    let turns = [
        ChatTurn {
            role: "system".into(),
            content: "-Be kind".into(),
        },
        ChatTurn {
            role: "user".into(),
            content: "Hi".into(),
        },
        ChatTurn {
            role: "assistant".into(),
            content: "Hello".into(),
        },
        ChatTurn {
            role: "user".into(),
            content: "Again".into(),
        },
    ];
    for (tool, wanted, failing) in [
        ("claude", "Hi", &["fail", "early"][..]),
        ("codex", "Hello\n\nagain", &["fail", "error", "early"]),
        ("grok", "Hey", &["fail", "refuse"]),
    ] {
        let listed = cli::list_models(&home.paths, tool).unwrap();
        assert_eq!(listed.len(), 1);
        let id = listed[0].id.clone();
        home.choose(&id, true);
        assert_eq!(home.reply(&id, Some(&image)).unwrap().text, wanted);
        let reply = generate(
            &home.paths,
            Purpose::Conversation,
            &id,
            "x",
            &turns,
            &settings,
            None,
            None,
            &|| false,
            &mut |_| Ok(()),
        )
        .unwrap();
        assert_eq!(reply.text, wanted);
        for bad in failing {
            let id = format!("cli:{tool}:{bad}");
            home.choose(&id, false);
            assert!(home.reply(&id, None).is_err(), "{id}");
        }
        mode("crash");
        assert!(home.reply(&id, None).is_err());
        assert!(cli::list_models(&home.paths, tool).is_err());
        mode("silent");
        assert!(home
            .reply(&id, None)
            .unwrap_err()
            .to_string()
            .contains("ended early"));
        mode("hang");
        let started = Instant::now();
        let stop = || started.elapsed() > Duration::from_millis(100);
        let reply = generate(
            &home.paths,
            Purpose::Conversation,
            &id,
            "x",
            &[],
            &settings,
            None,
            None,
            &stop,
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(reply.stopped);
        mode("");
    }
    home.choose("cli:claude:whole", false);
    assert_eq!(home.reply("cli:claude:whole", None).unwrap().text, "Whole");
    mode("empty");
    assert!(cli::list_models(&home.paths, "claude").is_err());
    assert!(models(&home.paths)[0].name.ends_with(')'));
}

#[cfg(unix)]
#[test]
fn runtime_and_local_mcp_use_the_chosen_model() {
    let home = Home::new();
    let runtime = runtime(&home.paths);
    runtime.enable_mocks().unwrap();
    let mcp = |name: &str, args: Value| -> Value {
        let out = crate::mcp::call(&runtime, name, &args, true)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        serde_json::from_str(&out).unwrap()
    };
    let server = home.serve(|call| {
        if call.method == "GET" {
            models_answer()
        } else {
            said("From the API")
        }
    });
    mcp(
        "connect_provider",
        json!({"provider": "venice", "method": "api_key", "api_key": "venice-key"}),
    );
    let view = mcp(
        "connect_provider",
        json!({"provider": "groq", "method": "api_key", "fields": "{\"api_key\":\"groq-key\"}"}),
    );
    assert!(!view.to_string().contains("groq-key"));
    mcp(
        "connect_provider",
        json!({"provider": "together", "method": "api_key", "fields": {"api_key": "tg-key"}}),
    );
    assert!(mcp("get_conversation_sources", json!({}))["providers"].is_array());
    mcp("cancel_provider_login", json!({}));
    mcp("disconnect_provider", json!({"provider": "together"}));

    let local = mcp("search_conversation_models", json!({"source": "local"}));
    let local_id = text(&local, "/0/id").to_string();
    assert!(!local_id.is_empty());
    mcp("search_conversation_models", json!({"source": "network"}));
    let found = mcp(
        "search_conversation_models",
        json!({"source": "api", "provider": "venice", "query": "ALPH"}),
    );
    assert_eq!(found.as_array().unwrap().len(), 1);
    let id = text(&found, "/0/id").to_string();
    mcp(
        "use_conversation_model",
        json!({"model_id": id, "name": "Alpha", "vision": "true", "context": 8000}),
    );
    mcp("use_conversation_model", json!({"model_id": id}));
    assert!(saved_model(&home.paths, &id).unwrap().vision);
    assert!(runtime.sees_images(&id));
    let embedding = crate::mcp::call(
        &runtime,
        "select_model",
        &json!({"type": "embedding", "model_id": id}),
        true,
    );
    assert!(embedding.is_err());
    mcp(
        "use_provider_model",
        json!({"type": "image_recognition", "model_id": id}),
    );
    assert_eq!(runtime.settings().unwrap().image_recognition_model_id, id);
    assert!(crate::mcp::call(
        &runtime,
        "use_provider_model",
        &json!({"type": "guard", "model_id": id}),
        true
    )
    .is_err());
    assert!(crate::mcp::call(
        &runtime,
        "use_provider_model",
        &json!({"type": "nope", "model_id": id}),
        true
    )
    .is_err());
    mcp("add_provider", json!({"provider": "openrouter"}));
    assert_eq!(
        mcp("list_providers", json!({}))["registered"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    assert_eq!(
        mcp("list_providers", json!({"type": "audio"}))
            .as_array()
            .unwrap()
            .len(),
        5
    );
    mcp(
        "configure_provider",
        json!({"provider": "openrouter", "enabled": "false", "label": "R", "off_types": "image_recognition"}),
    );
    mcp(
        "configure_provider",
        json!({"provider": "openrouter", "off_types": [], "venice_prompt": false}),
    );
    mcp("configure_provider", json!({"provider": "openrouter"}));
    let searched = mcp(
        "search_type_models",
        json!({"type": "conversation", "query": "alpha", "provider": "venice"}),
    );
    assert_eq!(searched["results"][0]["action"], "use");
    mcp("remove_provider", json!({"provider": "openrouter"}));
    mcp("use_conversation_model", json!({"model_id": local_id}));
    let setup = runtime
        .save_setup(ModelSetupDraft {
            name: "API".into(),
            model_id: id.clone(),
            ..ModelSetupDraft::default()
        })
        .unwrap();
    mcp("use_conversation_model", json!({"model_id": id}));
    assert_eq!(runtime.settings().unwrap().conversation_setup_id, setup.id);
    assert!(runtime.settings().unwrap().conversation_chosen);

    assert!(runtime
        .status()
        .unwrap()
        .models
        .iter()
        .any(|model| model.spec.id == id));
    assert!(!runtime.model_thinking(&id).unwrap().supported);
    assert_eq!(
        runtime.model_context_limit(&id).unwrap().context_limit,
        Some(8000)
    );
    let test = GenerateRequest {
        prompt: "Hi".into(),
        model_id: Some(id.clone()),
        image_path: None,
    };
    allow(&home.paths, &id, Purpose::Conversation);
    allow(&home.paths, &id, Purpose::ImageRecognition);
    assert_eq!(runtime.generate(test).unwrap().text, "From the API");
    let image = home.file("a.png", b"\x89PNG");
    let seen = runtime
        .generate(GenerateRequest {
            prompt: "Look".into(),
            model_id: Some(id.clone()),
            image_path: Some(image.display().to_string()),
        })
        .unwrap();
    assert!(!seen.offline && seen.runner_id == "venice");
    assert!(runtime
        .generate(GenerateRequest {
            prompt: " ".into(),
            model_id: Some(id.clone()),
            image_path: None
        })
        .is_err());

    let user = mcp("save_profile", json!({"kind": "user", "name": "Me"}));
    let ai = mcp("save_profile", json!({"kind": "ai", "name": "Mara"}));
    let chat = runtime
        .start_chat(text(&user, "/id"), text(&ai, "/id"))
        .unwrap();
    let chat = runtime.send_chat(&chat.id, "Hello Mara").unwrap();
    assert!(chat
        .messages
        .iter()
        .any(|message| message.text.contains("From the API")));
    assert_eq!(
        server.last().json()["venice_parameters"]["include_venice_system_prompt"],
        false
    );

    install_tools(&home);
    assert_eq!(mcp("list_cli_tools", json!({}))[0]["found"], true);
    mcp("login_cli_tool", json!({"tool": "grok"}));
    let found = mcp(
        "search_conversation_models",
        json!({"source": "cli", "provider": "grok"}),
    );
    let grok = text(&found, "/0/id").to_string();
    mcp(
        "use_conversation_model",
        json!({"model_id": grok, "vision": true}),
    );
    allow(&home.paths, &grok, Purpose::Conversation);
    let reply = runtime
        .generate_tools(
            &grok,
            runtime.settings().unwrap(),
            "help",
            &mut ToolChat::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
    assert_eq!(reply.content, "Hey");
    std::thread::sleep(Duration::from_millis(300));
}

#[test]
fn registered_providers_keep_their_own_settings() {
    let home = Home::new();
    let server = home.serve(|call| {
        if call.path.contains("/models") {
            models_answer()
        } else {
            said("hi")
        }
    });
    let view = home.act(json!({"action": "status"})).unwrap();
    assert!(view["registered"].as_array().unwrap().is_empty());
    assert_eq!(view["available"][0]["id"], "local");
    assert!(view["available"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["id"] == "claude"));
    assert!(home
        .act(json!({"action": "configure", "provider": "local", "enabled": false}))
        .is_err());
    home.act(json!({"action": "register", "provider": "local"}))
        .unwrap();

    home.act(json!({"action": "register", "provider": "venice"}))
        .unwrap();
    home.act(json!({"action": "register", "provider": "claude"}))
        .unwrap();
    assert!(home
        .act(json!({"action": "register", "provider": "nope"}))
        .is_err());
    assert!(home
        .act(json!({"action": "configure", "provider": "groq", "enabled": false}))
        .is_err());
    assert!(home
        .act(json!({"action": "configure", "provider": "venice", "off_types": ["guard"]}))
        .is_err());
    home.connect("venice", "api_key", &[("api_key", "key1")])
        .unwrap();
    let view = home.act(json!({"action": "configure", "provider": "venice", "label": " Mine ", "off_types": ["image_recognition"], "venice_prompt": true})).unwrap();
    let venice = view["registered"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == "venice")
        .unwrap()
        .clone();
    assert_eq!(venice["name"], "Mine");
    assert_eq!(
        venice["types"],
        json!(["conversation", "image_generation", "audio", "embedding"])
    );
    home.choose("api:venice:zeta", false);
    home.reply("api:venice:zeta", None).unwrap();
    assert_eq!(
        server.last().json()["venice_parameters"]["include_venice_system_prompt"],
        true
    );
    assert!(api::call(&home.paths, "venice", "/models", None).is_ok());

    let runtime = runtime(&home.paths);
    let found = crate::model_search::search(
        &runtime,
        &crate::model_search::Query {
            kind: "conversation".into(),
            query: "alpha".into(),
            provider: "venice".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(found.results.len(), 1);
    assert_eq!(found.results[0].provider_name, "Mine");

    home.act(json!({"action": "configure", "provider": "local", "enabled": false}))
        .unwrap();
    let serving = registry::serving(&home.paths, "conversation").unwrap();
    assert!(serving.iter().all(|item| item.id != "local"));
    assert!(registry::serving(&home.paths, "guard").unwrap().is_empty());

    home.act(json!({"action": "disconnect", "provider": "venice"}))
        .unwrap();
    assert!(registry::providers(&home.paths)
        .unwrap()
        .iter()
        .any(|item| item.id == "venice" && !item.connected));
    home.act(json!({"action": "remove", "provider": "venice"}))
        .unwrap();
    home.act(json!({"action": "remove", "provider": "claude"}))
        .unwrap();
    assert!(home
        .act(json!({"action": "remove", "provider": "local"}))
        .is_err());
    assert_eq!(registry::providers(&home.paths).unwrap().len(), 1);
    assert!(details(&home.paths).unwrap().is_empty());
}

#[test]
fn existing_local_setups_keep_local() {
    let home = Home::new();
    assert!(!registry::local_registered(&home.paths));
    crate::mock::install_runner(&home.paths).unwrap();
    let view = home.act(json!({"action": "status"})).unwrap();
    assert_eq!(view["registered"][0]["id"], "local");
    crate::runners::save_installed(&home.paths, &[]).unwrap();
    assert!(registry::local_registered(&home.paths));

    let other = Home::new();
    crate::mock::install_model(&other.paths, crate::mock::MOCK_CHAT_MODEL_ID).unwrap();
    crate::runners::save_installed(&other.paths, &[]).unwrap();
    assert!(registry::local_registered(&other.paths));
}

const PNG64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

fn media_answer(call: &Call) -> (u16, String) {
    let path = call.path.as_str();
    let body = call.json();
    let model = text(&body, "/model").to_string();
    let b64 = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
    if path.ends_with("/images/generations") || path.ends_with("/images") {
        return ok(match model.as_str() {
            "linked" => json!({"data": [{"url": format!("data:image/png;base64,{PNG64}")}]}),
            "jpeg" => {
                json!({"data": [{"b64_json": b64(&[0xff, 0xd8, 0xff, 0xda, 0, 2, 0xff, 0xd9])}]})
            }
            "cut" => json!({"data": [{"b64_json": b64(&[0xff, 0xd8, 0xff, 0xd9])}]}),
            "webp" => json!({"data": [{"url": "https://files.example/one.webp"}]}),
            "plain" => json!({"data": [{"url": "http://files.example/x"}]}),
            "junk" => json!({"data": [{"b64_json": b64(b"junk")}]}),
            "none" => json!({"data": []}),
            _ => json!({"data": [{"b64_json": PNG64}]}),
        });
    }
    if path.ends_with("/one.webp") {
        return (200, "RIFF\u{12}\0\0\0WEBPVP8L\u{5}\0\0\0/\0\0\0\0\0".into());
    }
    if path.contains("/fal-ai/") {
        return ok(json!({"images": [{"url": format!("data:image/png;base64,{PNG64}")}]}));
    }
    if path.contains("/huggingface.co/api/models/") {
        let status = if path.contains("gone") {
            "staging"
        } else {
            "live"
        };
        return ok(
            json!({"inferenceProviderMapping": {"fal-ai": {"providerId": "fal/x", "status": status}}}),
        );
    }
    if path.contains("/huggingface.co/api/models?") {
        let live = |provider: &str| json!([{"provider": provider, "status": "live"}]);
        return ok(json!([
            {"id": "org/flux", "inferenceProviderMapping": live("fal-ai")},
            {"id": "org/embed", "inferenceProviderMapping": live("hf-inference")},
            {"id": "hexgrad/Kokoro-82M", "inferenceProviderMapping": live("x")},
        ]));
    }
    if path.ends_with("/feature-extraction") {
        let count = body["inputs"].as_array().unwrap().len();
        if path.contains("flat") {
            return ok(json!([1.0, 0.0]));
        }
        if path.contains("bad") {
            return ok(json!({}));
        }
        return ok(json!(vec![json!([0.0, 2.0]); count]));
    }
    if path.ends_with("/embeddings") {
        let count = body["input"].as_array().unwrap().len();
        return ok(
            json!({"data": (0..count).map(|index| json!({"index": index, "embedding": [1.0, 0.0]})).collect::<Vec<_>>()}),
        );
    }
    if path.ends_with("/moderations") {
        return ok(match text(&body, "/input") {
            "bad" => {
                json!({"results": [{"flagged": true, "categories": {"sexual/minors": true, "hate": false}}]})
            }
            input if input.contains("flagged harbor") => {
                json!({"results": [{"flagged": true, "categories": {"sexual/minors": true}}]})
            }
            input if input.contains("photo harbor") => {
                json!({"results": [{"flagged": true, "categories": {"sexual": true}}]})
            }
            "empty" => json!({"results": []}),
            "odd" => json!({"results": [{}]}),
            _ => json!({"results": [{"flagged": false}]}),
        });
    }
    if path.ends_with("/chat/completions") {
        if body.get("modalities").is_some() {
            if model == "silent" {
                return ok(json!({"choices": [{"message": {}}]}));
            }
            return ok(
                json!({"choices": [{"message": {"audio": {"data": b64(b"RIFF\0\0\0\0WAVE")}}}]}),
            );
        }
        return said("safe");
    }
    if path.ends_with("/audio/speech") {
        return (
            200,
            match model.as_str() {
                "ogg" => "OggS".into(),
                "flac" => "fLaC".into(),
                "wav" => "RIFF\0\0\0\0WAVEdata\u{2}\0\0\0ab".into(),
                "silent" => "{}".into(),
                _ => "ID3".into(),
            },
        );
    }
    if path.ends_with("/voices") {
        return ok(
            json!({"data": [{"model": "tts-one", "voices": [{"name": "ana"}]}, {"model": "mute", "voices": []}]}),
        );
    }
    if path.contains("/moderation-models") {
        return ok(
            json!({"data": [{"id": "meta-llama/llama-guard-4-12b"}, {"id": "omni-moderation-latest"}]}),
        );
    }
    let listed = path.split("type=").nth(1).unwrap_or("");
    ok(json!({"data": [
        {"id": "gpt-image-1", "type": listed, "supported_parameters": {"output_format": {"values": ["png"]}, "aspect_ratio": {"values": ["1:1"]}, "input_references": {"max": 2}}},
        {"id": "flux-dev", "type": listed, "supported_parameters": {"output_format": {"values": ["svg"]}}},
        {"id": "gpt-audio-1.5", "type": listed, "category": "audio_tts", "supported_voices": ["a"], "model_spec": {"voices": ["b"]}, "supported_parameters": {"voices": ["c"]}},
        {"id": "kokoro-tts", "type": listed, "category": "audio_tts", "supported_parameters": {"voices": ["c"], "default_voice": "d"}},
        {"id": "text-embedding-3-small", "type": listed, "context_length": 8000},
        {"id": "meta-llama/llama-guard-4-12b", "type": listed},
        {"id": "openai/gpt-oss-safeguard-20b", "type": listed},
        {"id": "omni-moderation-latest", "type": listed},
        {"id": "meta-llama/llama-prompt-guard-2-86m"},
        {"id": "nvidia/nemotron-3.5-content-safety"},
        {"id": "off", "available": false},
        {"name": "nameless"},
    ]}))
}

#[test]
fn providers_serve_media_embedding_and_guard_models() {
    let home = Home::new();
    let server = home.serve(media_answer);
    for id in [
        "openai",
        "openrouter",
        "groq",
        "together",
        "venice",
        "nanogpt",
        "huggingface",
    ] {
        home.connect(id, "api_key", &[("api_key", "key")]).unwrap();
    }
    home.act(json!({"action": "connect", "provider": "custom", "method": "none", "base_url": format!("{}/v1", server.url), "fields": {}})).unwrap();
    let pick = |provider: &str, model: &str, kind: &str| {
        let id = format!("api:{provider}:{model}");
        allow(
            &home.paths,
            &id,
            serde_json::from_value(json!(kind)).unwrap(),
        );
        home.act(json!({"action": "choose", "id": id, "name": model, "type": kind}))
            .unwrap();
        id
    };
    for provider in [
        "openai",
        "openrouter",
        "groq",
        "together",
        "venice",
        "nanogpt",
        "huggingface",
        "custom",
    ] {
        for kind in registry::supported_by(&home.paths, provider).unwrap() {
            let found = media::list_models(&home.paths, provider, kind).unwrap();
            if !registry::HOSTED_TYPES.contains(&kind) {
                assert!(!found.is_empty(), "{provider} {kind}");
                assert!(found.iter().all(|model| model.kind == kind));
            }
        }
    }
    assert!(media::list_models(&home.paths, "groq", "embedding").is_err());
    let guards = media::list_models(&home.paths, "nanogpt", "guard").unwrap();
    assert!(guards
        .iter()
        .any(|model| model.model == "omni-moderation-latest"));
    assert!(guards
        .iter()
        .all(|model| !model.model.contains("prompt-guard") && !model.model.contains("nemotron")));
    let nemotron = "api:nanogpt:nvidia/nemotron-3.5-content-safety";
    assert!(home
        .act(json!({"action": "choose", "id": nemotron, "name": "n", "type": "guard"}))
        .is_err());

    let photo = home.file("ref.png", b"\x89PNG");
    let draw = |provider: &str, model: &str| {
        media::image(
            &home.paths,
            &pick(provider, model, "image_generation"),
            "a harbor",
            512,
            512,
            &[&photo],
        )
    };
    for provider in ["openrouter", "nanogpt"] {
        let made = draw(provider, "gpt-image-1").unwrap();
        assert_eq!((made.extension, made.references), ("png", 1));
        assert_eq!(server.last().json()["aspect_ratio"], "1:1");
    }
    assert_eq!(draw("venice", "linked").unwrap().extension, "png");
    assert_eq!(server.last().json()["response_format"], "b64_json");
    assert_eq!(draw("openai", "jpeg").unwrap().extension, "jpg");
    assert_eq!(draw("custom", "webp").unwrap().extension, "webp");
    assert!(!server
        .last()
        .headers
        .to_lowercase()
        .contains("authorization"));
    assert_eq!(draw("huggingface", "org/flux").unwrap().extension, "png");
    for (provider, model) in [
        ("openai", "plain"),
        ("openai", "junk"),
        ("openai", "cut"),
        ("openai", "none"),
        ("huggingface", "org/gone"),
    ] {
        assert!(draw(provider, model).is_err(), "{model}");
    }
    assert!(media::image(&home.paths, "api:openai:gpt-image-1", "x", 1, 1, &[]).is_err());

    let speak = |provider: &str, model: &str| {
        media::speech(&home.paths, &pick(provider, model, "audio"), "Hello there")
    };
    for (provider, model, voice) in [
        ("openrouter", "gpt-audio-1.5", "a"),
        ("venice", "gpt-audio-1.5", "b"),
        ("nanogpt", "gpt-audio-1.5", "c"),
        ("nanogpt", "kokoro-tts", "d"),
        ("together", "tts-one", "ana"),
        ("huggingface", "hexgrad/Kokoro-82M", "af_heart"),
        ("groq", "orpheus", "troy"),
        ("groq", "orpheus-arabic", "fahad"),
        ("custom", "kokoro", "af_heart"),
        ("custom", "tts", "alloy"),
    ] {
        assert_eq!(speak(provider, model).unwrap().1, "mp3");
        assert_eq!(server.last().json()["voice"], voice, "{provider} {model}");
    }
    for (model, extension) in [("ogg", "ogg"), ("flac", "flac"), ("wav", "wav")] {
        assert_eq!(speak("openrouter", model).unwrap().1, extension);
    }
    assert_eq!(speak("openai", "gpt-audio-1.5").unwrap().1, "wav");
    assert!(speak("openai", "silent").is_err() && speak("venice", "silent").is_err());
    let long = "word ".repeat(60);
    assert_eq!(
        media::speech(&home.paths, &pick("groq", "wav", "audio"), &long)
            .unwrap()
            .1,
        "wav"
    );

    let texts: Vec<String> = (0..40).map(|index| index.to_string()).collect();
    assert_eq!(
        media::embed(
            &home.paths,
            &pick("openai", "text-embedding-3-small", "embedding"),
            &texts
        )
        .unwrap()
        .len(),
        40
    );
    assert_eq!(
        media::embed(
            &home.paths,
            &pick("huggingface", "org/embed", "embedding"),
            &texts[..2]
        )
        .unwrap()[0],
        [0.0, 1.0]
    );
    assert_eq!(
        media::embed(
            &home.paths,
            &pick("huggingface", "org/flat", "embedding"),
            &texts[..1]
        )
        .unwrap()
        .len(),
        1
    );
    assert!(media::embed(
        &home.paths,
        &pick("huggingface", "org/bad", "embedding"),
        &texts[..1]
    )
    .is_err());

    let moderator = pick("openai", "omni-moderation-latest", "guard");
    assert!(media::moderates(&moderator) && !media::moderates("local"));
    assert_eq!(
        media::moderate(&home.paths, &moderator, "bad").unwrap(),
        "unsafe\nsexual minors"
    );
    assert!(
        media::moderate(&home.paths, &moderator, "empty").is_err()
            && media::moderate(&home.paths, &moderator, "odd").is_err()
    );
    assert!(media::embed(&home.paths, &moderator, &texts).is_err());

    let runtime = runtime(&home.paths);
    let mcp = |name: &str, args: Value| {
        crate::mcp::call(&runtime, name, &args, true)
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    };
    let request = |id: &str, prompt: &str| crate::media::MediaRequest {
        prompt: prompt.into(),
        model_id: Some(id.into()),
        image_path: None,
        strength: None,
        negative: None,
        persona_reference: false,
        references: Vec::new(),
    };
    mcp(
        "use_provider_model",
        json!({"type": "guard", "model_id": moderator}),
    );
    let image = "api:openrouter:gpt-image-1";
    mcp(
        "use_provider_model",
        json!({"type": "image_generation", "model_id": image}),
    );
    let mut asked = request(image, "a quiet harbor");
    asked.image_path = Some(photo.display().to_string());
    let made = runtime.generate_image(asked).unwrap();
    assert_eq!(
        (made.runner_id.as_str(), made.offline),
        ("openrouter", false)
    );
    assert!(
        crate::image_mark::read(&std::fs::read(&made.path).unwrap())
            .unwrap()
            .from_reference_photo
    );
    let refused = |id: &str, prompt: &str, photo: Option<&Path>| {
        let mut asked = request(id, prompt);
        asked.image_path = photo.map(|path| path.display().to_string());
        runtime.generate_image(asked).unwrap_err().to_string()
    };
    assert!(refused(image, "an intimate harbor", Some(&photo)).contains("reference_photo"));
    assert!(refused(image, "an intimate harbor", Some(&made.path)).contains("reference_photo"));
    assert!(refused(image, "a flagged harbor", None).contains(crate::safety::MINOR_SAFETY));
    assert!(refused(image, "a photo harbor", Some(&photo)).contains("reference_photo"));
    let plain = runtime
        .generate_image(request(image, "a photo harbor"))
        .unwrap();
    assert!(
        !crate::image_mark::read(&std::fs::read(&plain.path).unwrap())
            .unwrap()
            .from_reference_photo
    );
    assert!(runtime.image_model_layout(image).unwrap().ready);
    assert!(runtime.generate_image(request(image, " ")).is_err());
    let replacement = "api:groq:openai/gpt-oss-safeguard-20b";
    for (tool, args) in [
        (
            "use_provider_model",
            json!({"type":"guard","model_id":replacement}),
        ),
        ("use_conversation_model", json!({"model_id":moderator})),
        ("remove_provider", json!({"provider":"openai"})),
        ("disconnect_provider", json!({"provider":"openai"})),
        (
            "configure_provider",
            json!({"provider":"openai","off_types":["guard"]}),
        ),
    ] {
        assert!(crate::mcp::call(&runtime, tool, &args, true).is_err());
    }
    assert_eq!(runtime.settings().unwrap().guard_model_id, moderator);
    let mut switched = runtime.settings().unwrap();
    switched.guard_model_id = pick("groq", "openai/gpt-oss-safeguard-20b", "guard");
    runtime.save_desktop_settings(switched, &[]).unwrap();
    runtime
        .generate_image(request(image, "a quiet harbor"))
        .unwrap();
    assert!(server.find("/chat/completions").path.contains("groq"));
    let mut settings = runtime.settings().unwrap();
    settings.guard_model_id = image.into();
    assert!(crate::guard::chosen(&home.paths, &settings).is_err());
    update(&home.paths, |store| {
        store.models.push(ChoiceModel {
            id: nemotron.into(),
            model: "nvidia/nemotron-3.5-content-safety".into(),
            name: "n".into(),
            vision: false,
            context: None,
            kind: "guard".into(),
            price: None,
            details: Default::default(),
        });
        Ok(())
    })
    .unwrap();
    settings.guard_model_id = nemotron.into();
    assert!(crate::guard::chosen(&home.paths, &settings).is_err());
    assert!(runtime
        .status()
        .unwrap()
        .models
        .iter()
        .any(|model| model.provider_type.as_deref() == Some("guard")));

    let voice = "api:openrouter:gpt-audio-1.5";
    allow(&home.paths, voice, Purpose::Audio);
    mcp(
        "use_provider_model",
        json!({"type": "audio", "model_id": voice}),
    );
    assert!(runtime
        .generate_audio(request(voice, "Hello"))
        .unwrap()
        .path
        .starts_with(home.paths.outputs_dir()));
    assert!(runtime.generate_audio(request(voice, " ")).is_err());

    let embedder = "api:openai:text-embedding-3-small";
    allow(&home.paths, embedder, Purpose::Embedding);
    mcp(
        "use_provider_model",
        json!({"type": "embedding", "model_id": embedder}),
    );
    assert_eq!(runtime.settings().unwrap().embedding_query_prefix, "");
    runtime.reindex_embeddings(None).unwrap();
    assert!(
        !crate::embed_runtime::memory_embedding_plan(&home.paths, &HttpDownloader)
            .unwrap()
            .needed
    );
    let hosted = crate::embed_runtime::memory_embedder(&home.paths)
        .unwrap()
        .unwrap();
    assert_eq!(hosted.model_id(), embedder);
    assert_eq!(hosted.embed("x").unwrap(), [1.0, 0.0]);
    assert_eq!(hosted.embed_query("x").unwrap(), [1.0, 0.0]);
    assert!(crate::mcp::call(
        &runtime,
        "select_model",
        &json!({"type": "conversation", "model_id": embedder}),
        true
    )
    .is_err());
    mcp(
        "search_type_models",
        json!({"type": "embedding", "provider": "openai"}),
    );
    assert!(crate::mcp::call(
        &runtime,
        "search_models",
        &json!({"query": "x", "filters": {"nope": 1}}),
        false
    )
    .is_err());
    let mut settings = runtime.settings().unwrap();
    settings.embedding_model_id = "mock-embed".into();
    assert_eq!(
        runtime
            .save_settings(settings)
            .unwrap()
            .embedding_query_prefix,
        "query: "
    );
    let mut settings = runtime.settings().unwrap();
    for model in [
        &mut settings.image_generation_model_id,
        &mut settings.audio_model_id,
        &mut settings.embedding_model_id,
        &mut settings.guard_model_id,
    ] {
        *model = "api:openai:gone".into();
    }
    runtime.save_settings(settings).unwrap();
    registry::remove(&home.paths, "openai").unwrap();
    let left = runtime.settings().unwrap();
    assert!(
        left.image_generation_model_id.is_empty()
            && left.audio_model_id.is_empty()
            && left.embedding_model_id.is_empty()
            && left.guard_model_id.is_empty()
    );
    assert_eq!(left.embedding_query_prefix, "query: ");
}

#[test]
fn openrouter_models_carry_their_prices() {
    let home = Home::new();
    let server = home.serve(|call| {
        let body = if call.path.ends_with("/endpoints") {
            json!({"endpoints": [{"pricing": [{"billable": "output_image", "unit": "image", "cost_usd": 0.03}]}]})
        } else if call.path.ends_with("/images/models") {
            json!({"data": [
                {"id": "a/paint", "endpoints": "/api/v1/images/models/a/paint/endpoints"},
                {"id": "a/lost", "endpoints": "/api/v1/images/models/a/lost/missing"},
                {"id": "a/none"},
            ]})
        } else {
            json!({"data": [
                {"id": "a/chat", "pricing": {"prompt": "0.000001", "completion": "0.000002"}},
                {"id": "meta-llama/llama-guard-4-12b", "pricing": {"prompt": "0", "completion": "0"}},
            ]})
        };
        (200, body.to_string())
    });
    home.connect("openrouter", "api_key", &[("api_key", "key")])
        .unwrap();
    let chat = media::list_models(&home.paths, "openrouter", "conversation").unwrap();
    assert_eq!(chat[0].price.as_ref().unwrap().charges.len(), 2);
    let guard = media::list_models(&home.paths, "openrouter", "guard").unwrap();
    assert!(guard[0].price.as_ref().unwrap().free);
    for _ in 0..2 {
        let images = media::list_models(&home.paths, "openrouter", "image_generation").unwrap();
        let paint = images
            .iter()
            .find(|model| model.model == "a/paint")
            .unwrap();
        assert_eq!(paint.price.as_ref().unwrap().charges[0].usd, 0.03);
    }
    let asked = lock(&server.calls)
        .iter()
        .filter(|call| call.path.ends_with("/endpoints"))
        .count();
    assert_eq!(asked, 1);
    assert!(api::fetch_each(&home.paths, preset("groq").unwrap(), &["/x"], 1).is_empty());
}

//! Browser sign-ins and short-lived access tokens.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::signature::{RsaPublicKeyComponents, RSA_PKCS1_2048_8192_SHA256};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::wallet::hex;
use super::{
    client, endpoint, failure, http_error, identity, load, lock, now, open_browser, post_json,
    query, quick, read_json, save_connection, text, update, Connection, Preset, APP_NAME,
};
use crate::error::{Error, Result};
use crate::i18n::{self, keys::core::oauth as pages, Locale};
use crate::network::channel;
use crate::paths::AppPaths;
use crate::settings::app_locale;

const OPENAI_AUTH: &str = "https://auth.openai.com";
const OPENAI_TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const OPENAI_RESOURCE: &str = "https://api.openai.com/v1";
const PLAN_SCOPE: &str = "chatgpt.tokens.use.direct";
const DYNAMIC: &str = "dynamic_agent_client";
const HF: &str = "https://huggingface.co/oauth";
const HF_SCOPE: &str = "openid profile inference-api";
const EXCHANGE: &str = "urn:ietf:params:oauth:grant-type:token-exchange";
const JWT: &str = "urn:ietf:params:oauth:token-type:jwt";
const WAIT: Duration = Duration::from_secs(300);

/// Held while tokens are renewed, so a rotating refresh token is used once.
pub(crate) static RENEWING: Mutex<()> = Mutex::new(());

struct Attempt {
    provider: String,
    code: String,
    error: String,
    running: Arc<AtomicBool>,
}

fn attempts() -> &'static Mutex<HashMap<PathBuf, Attempt>> {
    static ALL: OnceLock<Mutex<HashMap<PathBuf, Attempt>>> = OnceLock::new();
    ALL.get_or_init(Default::default)
}

fn random_text() -> Result<String> {
    Ok(URL_SAFE_NO_PAD.encode(channel::random()?))
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn host_id(paths: &AppPaths) -> Result<String> {
    update(paths, |store| {
        if store.host_id.is_empty() {
            let mut bytes = channel::random()?[..16].to_vec();
            bytes[6] = (bytes[6] & 0x0f) | 0x40;
            bytes[8] = (bytes[8] & 0x3f) | 0x80;
            let h = hex(&bytes);
            store.host_id = format!(
                "urn:uuid:{}-{}-{}-{}-{}",
                &h[..8],
                &h[8..12],
                &h[12..16],
                &h[16..20],
                &h[20..]
            );
        }
        Ok(store.host_id.clone())
    })
}

pub(crate) fn pending(paths: &AppPaths) -> Value {
    match lock(attempts()).get(&paths.home) {
        Some(attempt) => json!({
            "provider": attempt.provider,
            "waiting": attempt.running.load(Ordering::SeqCst),
            "code": attempt.code,
            "error": attempt.error,
        }),
        None => Value::Null,
    }
}

pub(crate) fn cancel(paths: &AppPaths) {
    if let Some(attempt) = lock(attempts()).remove(&paths.home) {
        attempt.running.store(false, Ordering::SeqCst);
    }
}

fn begin(paths: &AppPaths, provider: &str, code: &str) -> Arc<AtomicBool> {
    let running = Arc::new(AtomicBool::new(true));
    lock(attempts()).insert(
        paths.home.clone(),
        Attempt {
            provider: provider.into(),
            code: code.into(),
            error: String::new(),
            running: running.clone(),
        },
    );
    running
}

fn finish(
    paths: &AppPaths,
    provider: &str,
    running: &Arc<AtomicBool>,
    outcome: Result<Connection>,
) {
    let mut all = lock(attempts());
    let Some(attempt) = all
        .get_mut(&paths.home)
        .filter(|item| Arc::ptr_eq(&item.running, running))
    else {
        return;
    };
    running.store(false, Ordering::SeqCst);
    attempt.code.clear();
    match outcome.and_then(|connection| save_connection(paths, provider, connection)) {
        Ok(()) => {
            all.remove(&paths.home);
        }
        Err(error) => attempt.error = error.to_string(),
    }
}

/// Starts a sign-in that the user approves in the browser.
pub(crate) fn start(paths: &AppPaths, preset: &'static Preset, mut next: Connection) -> Result<()> {
    if next.method == "device" {
        return start_device(paths, preset, next);
    }
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let verifier = format!("{}{}", random_text()?, random_text()?);
    let state = random_text()?;
    let nonce = random_text()?;
    let code_challenge = challenge(&verifier);
    let callback = format!("http://127.0.0.1:{port}/auth/callback");
    let target = match preset.id {
        "openai" => {
            let saved = load(paths)?
                .connections
                .remove("openai")
                .filter(|item| item.method == "oauth");
            if let Some(saved) = &saved {
                next.client_id = saved.client_id.clone();
                next.account = saved.account.clone();
            }
            let host = host_id(paths)?;
            let scope = format!("openid profile email offline_access resource.invoke {PLAN_SCOPE}");
            let mut pairs = vec![
                ("ext_agent_host_id", host.as_str()),
                ("response_type", "code"),
                ("redirect_uri", callback.as_str()),
                ("scope", scope.as_str()),
                ("resource", OPENAI_RESOURCE),
                ("state", state.as_str()),
                ("nonce", nonce.as_str()),
                ("code_challenge_method", "S256"),
                ("code_challenge", code_challenge.as_str()),
            ];
            if next.client_id.is_empty() {
                pairs.extend([("client_id", DYNAMIC), ("agent_name_hint", APP_NAME)]);
            } else {
                pairs.push(("client_id", next.client_id.as_str()));
                if let Some(hint) = saved
                    .as_ref()
                    .map(|item| item.get("id_token"))
                    .filter(|hint| !hint.is_empty())
                {
                    pairs.push(("id_token_hint", hint));
                }
            }
            query(&format!("{OPENAI_AUTH}/api/accounts/authorize"), &pairs)?
        }
        "openrouter" => query(
            "https://openrouter.ai/auth",
            &[
                ("callback_url", &callback),
                ("code_challenge", &code_challenge),
                ("code_challenge_method", "S256"),
                ("key_label", APP_NAME),
                ("state", &state),
            ],
        )?,
        "nanogpt" => query(
            "https://nano-gpt.com/auth",
            &[
                ("callback_url", &callback),
                ("code_challenge", &code_challenge),
                ("code_challenge_method", "S256"),
                ("scope", "api.use models.read"),
                ("client_name", APP_NAME),
                ("state", &state),
            ],
        )?,
        _ => {
            if preset.id == "huggingface" {
                next.values
                    .insert("authorize_url".into(), format!("{HF}/authorize"));
                next.values
                    .insert("token_url".into(), format!("{HF}/token"));
                next.values.insert("scope".into(), HF_SCOPE.into());
            }
            let mut pairs = vec![
                ("response_type", "code"),
                ("client_id", next.get("client_id")),
                ("redirect_uri", callback.as_str()),
                ("state", state.as_str()),
                ("code_challenge_method", "S256"),
                ("code_challenge", code_challenge.as_str()),
            ];
            if !next.get("scope").is_empty() {
                pairs.push(("scope", next.get("scope")));
            }
            query(next.get("authorize_url"), &pairs)?
        }
    };
    open_browser(paths, &target)?;
    let running = begin(paths, preset.id, "");
    let paths = paths.clone();
    std::thread::spawn(move || {
        let outcome = wait_for_callback(&listener, &running, &state, app_locale(&paths))
            .and_then(|reply| exchange(&paths, preset, next, &reply, &verifier, &callback, &nonce));
        finish(&paths, preset.id, &running, outcome);
    });
    Ok(())
}

fn wait_for_callback(
    listener: &TcpListener,
    running: &AtomicBool,
    state: &str,
    locale: Locale,
) -> Result<HashMap<String, String>> {
    let end = Instant::now() + WAIT;
    while running.load(Ordering::SeqCst) && Instant::now() < end {
        let Ok((mut stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(30));
            continue;
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let mut line = String::new();
        let _ = BufReader::new(&stream).read_line(&mut line);
        let target = line.split_whitespace().nth(1).unwrap_or("");
        let parsed = reqwest::Url::parse(&format!("http://127.0.0.1{target}")).ok();
        let reply: HashMap<String, String> = parsed
            .filter(|url| url.path() == "/auth/callback")
            .map(|url| url.query_pairs().into_owned().collect())
            .unwrap_or_default();
        let matches = reply.get("state").is_some_and(|value| value == state);
        let denied = reply.contains_key("error") && (matches || !reply.contains_key("state"));
        let body = i18n::text(
            locale,
            match (matches, denied) {
                (true, false) => pages::SIGNED_IN,
                (_, true) => pages::CANCELLED,
                _ => pages::UNRELATED,
            },
        );
        let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        if denied {
            return Err(Error::msg("the sign-in was cancelled in the browser"));
        }
        if matches {
            if reply.get("code").is_none_or(String::is_empty) {
                return Err(Error::msg("the sign-in returned no code"));
            }
            return Ok(reply);
        }
    }
    Err(Error::msg("the sign-in timed out"))
}

fn exchange(
    paths: &AppPaths,
    preset: &Preset,
    mut next: Connection,
    reply: &HashMap<String, String>,
    verifier: &str,
    callback: &str,
    nonce: &str,
) -> Result<Connection> {
    let http = quick()?;
    let code = reply["code"].as_str();
    match preset.id {
        "openai" => {
            let issued = reply.get("client_id").map(String::as_str).unwrap_or("");
            if next.client_id.is_empty() {
                if issued.is_empty() || issued == DYNAMIC {
                    return Err(Error::msg("ChatGPT did not finish registering the app"));
                }
                next.client_id = issued.to_string();
                let registered = next.clone();
                update(paths, |store| {
                    store
                        .connections
                        .entry("openai".into())
                        .or_insert(registered);
                    Ok(())
                })?;
            } else if !issued.is_empty() && issued != next.client_id {
                return Err(Error::msg("ChatGPT answered for a different sign-in"));
            }
            let tokens = read_json(
                http.post(endpoint(paths, OPENAI_TOKEN)?).form(&[
                    ("grant_type", "authorization_code"),
                    ("client_id", next.client_id.as_str()),
                    ("code", code),
                    ("code_verifier", verifier),
                    ("redirect_uri", callback),
                    ("resource", OPENAI_RESOURCE),
                ]),
                &[code],
            )?;
            if !text(&tokens, "/scope")
                .split_whitespace()
                .any(|scope| scope == PLAN_SCOPE)
            {
                return Err(Error::msg(
                    "allow this app to use your ChatGPT plan, then sign in again",
                ));
            }
            let id_token = text(&tokens, "/id_token");
            let claims = verify_id_token(paths, id_token, &next.client_id, nonce)?;
            next.account = text(&claims, "/email").to_string();
            next.values.insert("id_token".into(), id_token.to_string());
            keep_tokens(&mut next, &tokens)?;
        }
        "openrouter" | "nanogpt" => {
            let (url, body) = if preset.id == "openrouter" {
                (
                    "https://openrouter.ai/api/v1/auth/keys",
                    json!({"code": code, "code_verifier": verifier, "code_challenge_method": "S256"}),
                )
            } else {
                (
                    "https://nano-gpt.com/api/v1/auth/keys",
                    json!({"grant_type": "authorization_code", "code": code, "code_verifier": verifier}),
                )
            };
            let answer = read_json(post_json(&http, &endpoint(paths, url)?, &body), &[code])?;
            next.access_token = text(&answer, "/key").to_string();
            next.client_id = text(&answer, "/client_id").to_string();
            if next.access_token.is_empty() {
                return Err(Error::msg(format!("{} did not return a key", preset.name)));
            }
        }
        _ => {
            let client_id = next.get("client_id").to_string();
            let tokens = read_json(
                http.post(endpoint(paths, next.get("token_url"))?).form(&[
                    ("grant_type", "authorization_code"),
                    ("client_id", client_id.as_str()),
                    ("code", code),
                    ("code_verifier", verifier),
                    ("redirect_uri", callback),
                ]),
                &[code],
            )?;
            next.client_id = client_id;
            keep_tokens(&mut next, &tokens)?;
        }
    }
    Ok(next)
}

fn decode_json(part: &str) -> Result<Value> {
    let bytes = URL_SAFE_NO_PAD
        .decode(part)
        .map_err(|_| Error::msg("the ID token is malformed"))?;
    serde_json::from_slice(&bytes).map_err(|_| Error::msg("the ID token is malformed"))
}

fn discovery(paths: &AppPaths) -> Result<Value> {
    read_json(
        quick()?.get(endpoint(
            paths,
            &format!("{OPENAI_AUTH}/.well-known/openid-configuration"),
        )?),
        &[],
    )
}

fn verify_id_token(paths: &AppPaths, token: &str, client_id: &str, nonce: &str) -> Result<Value> {
    let invalid = || Error::msg("the ChatGPT sign-in could not be verified");
    let parts: Vec<&str> = token.split('.').collect();
    let [head, body, signature] = parts.as_slice() else {
        return Err(invalid());
    };
    let header = decode_json(head)?;
    if text(&header, "/alg") != "RS256" {
        return Err(invalid());
    }
    let config = discovery(paths)?;
    let keys = read_json(
        quick()?.get(endpoint(paths, text(&config, "/jwks_uri"))?),
        &[],
    )?;
    let key = keys
        .pointer("/keys")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|key| text(key, "/kid") == text(&header, "/kid"))
        .ok_or_else(invalid)?;
    let bytes = |value: &str| URL_SAFE_NO_PAD.decode(value).map_err(|_| invalid());
    RsaPublicKeyComponents {
        n: bytes(text(key, "/n"))?,
        e: bytes(text(key, "/e"))?,
    }
    .verify(
        &RSA_PKCS1_2048_8192_SHA256,
        format!("{head}.{body}").as_bytes(),
        &bytes(signature)?,
    )
    .map_err(|_| invalid())?;
    let claims = decode_json(body)?;
    let audience =
        text(&claims, "/aud") == client_id || super::has(&claims, "/aud", client_id) == Some(true);
    let fresh = claims
        .pointer("/exp")
        .and_then(Value::as_u64)
        .is_some_and(|exp| exp > now());
    if text(&claims, "/iss") != text(&config, "/issuer")
        || !audience
        || !fresh
        || text(&claims, "/nonce") != nonce
    {
        return Err(invalid());
    }
    Ok(claims)
}

fn start_device(paths: &AppPaths, preset: &'static Preset, mut next: Connection) -> Result<()> {
    let http = quick()?;
    let hf = preset.id == "huggingface";
    let client_id = next.get("client_id").to_string();
    let (started, poll) = if hf {
        next.client_id = client_id.clone();
        next.values
            .insert("token_url".into(), format!("{HF}/token"));
        let started = read_json(
            http.post(endpoint(paths, &format!("{HF}/device"))?)
                .form(&[("client_id", client_id.as_str()), ("scope", HF_SCOPE)]),
            &[],
        )?;
        (started, endpoint(paths, &format!("{HF}/token"))?)
    } else {
        let started = read_json(
            post_json(
                &http,
                &endpoint(paths, "https://nano-gpt.com/api/cli-login/start")?,
                &json!({"client_name": APP_NAME}),
            ),
            &[],
        )?;
        (
            started,
            endpoint(paths, "https://nano-gpt.com/api/cli-login/poll")?,
        )
    };
    let device = text(&started, "/device_code").to_string();
    let page = [
        text(&started, "/verification_uri_complete"),
        text(&started, "/verification_uri"),
    ]
    .into_iter()
    .find(|page| page.starts_with("https://"))
    .unwrap_or("");
    if device.is_empty() || page.is_empty() {
        return Err(Error::msg(format!(
            "{} did not start the device sign-in",
            preset.name
        )));
    }
    open_browser(paths, page)?;
    let running = begin(paths, preset.id, text(&started, "/user_code"));
    let interval = started
        .pointer("/interval")
        .and_then(Value::as_u64)
        .unwrap_or(2)
        .clamp(1, 30);
    let lifetime = started
        .pointer("/expires_in")
        .and_then(Value::as_u64)
        .unwrap_or(600)
        .min(900);
    let paths = paths.clone();
    let mut pause = if cfg!(test) {
        Duration::from_millis(10)
    } else {
        Duration::from_secs(interval)
    };
    std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(lifetime);
        let outcome = loop {
            if !running.load(Ordering::SeqCst) || Instant::now() >= end {
                break Err(Error::msg("the sign-in timed out"));
            }
            std::thread::sleep(pause);
            let request = if hf {
                http.post(&poll).form(&[
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ("device_code", device.as_str()),
                    ("client_id", client_id.as_str()),
                ])
            } else {
                post_json(&http, &poll, &json!({"device_code": device}))
            };
            let response = match request.send() {
                Ok(response) => response,
                Err(error) => break Err(http_error(error)),
            };
            let status = response.status().as_u16();
            let answer: Value =
                serde_json::from_str(&response.text().unwrap_or_default()).unwrap_or(Value::Null);
            let refused = text(&answer, "/error");
            if hf && status == 200 {
                break keep_tokens(&mut next, &answer).map(|()| next);
            }
            if !hf && status == 200 && !text(&answer, "/key").is_empty() {
                next.access_token = text(&answer, "/key").to_string();
                break Ok(next);
            }
            if refused == "slow_down" {
                pause += if cfg!(test) {
                    Duration::ZERO
                } else {
                    Duration::from_secs(5)
                };
            } else if !(matches!(status, 202 | 429) || refused == "authorization_pending") {
                break Err(Error::msg("the device sign-in expired or was refused"));
            }
        };
        finish(&paths, preset.id, &running, outcome);
    });
    Ok(())
}

fn keep_tokens(connection: &mut Connection, tokens: &Value) -> Result<()> {
    let access = text(tokens, "/access_token");
    if access.is_empty() {
        return Err(Error::msg("the provider did not return an access token"));
    }
    connection.access_token = access.to_string();
    let refresh = text(tokens, "/refresh_token");
    if !refresh.is_empty() {
        connection.refresh_token = refresh.to_string();
    }
    connection.expires_at = match (
        tokens.pointer("/expires_at").and_then(Value::as_u64),
        tokens.pointer("/expires_in").and_then(Value::as_u64),
    ) {
        (Some(at), _) if at > 0 => at,
        (_, Some(seconds)) if seconds > 0 => now() + seconds,
        _ => 0,
    };
    Ok(())
}

pub(crate) fn renewable(connection: &Connection) -> bool {
    match connection.method.as_str() {
        "workload" | "x509" | "client_credentials" | "token_exchange" => true,
        "oauth" | "device" => !connection.refresh_token.is_empty(),
        _ => false,
    }
}

/// Trades the saved grant for a new access token.
pub(crate) fn renew(paths: &AppPaths, preset: &Preset, connection: &mut Connection) -> Result<()> {
    let http = client(identity(connection)?, Some(30))?;
    let subject = || {
        std::fs::read_to_string(connection.get("token_file"))
            .map(|token| token.trim().to_string())
            .map_err(|_| Error::msg("cannot read the identity token file"))
    };
    let tokens = match (preset.id, connection.method.as_str()) {
        ("openai", "workload" | "x509") => {
            let mut body = json!({
                "grant_type": EXCHANGE,
                "identity_provider_id": connection.get("identity_provider_id"),
                "service_account_id": connection.get("service_account_id"),
            });
            let (url, secret) = if connection.method == "x509" {
                body["subject_token_type"] = json!("urn:openai:params:oauth:token-type:x509");
                ("https://mtls.auth.openai.com/oauth/token", String::new())
            } else {
                let token = subject()?;
                body["subject_token_type"] = json!(JWT);
                body["subject_token"] = json!(token);
                ("https://auth.openai.com/oauth/token", token)
            };
            read_json(post_json(&http, &endpoint(paths, url)?, &body), &[&secret])?
        }
        ("openrouter", "workload") => {
            let token = subject()?;
            read_json(
                http.post(endpoint(paths, "https://openrouter.ai/api/v1/oauth/token")?)
                    .form(&[
                        ("grant_type", EXCHANGE),
                        ("subject_token_type", JWT),
                        (
                            "federation_policy_id",
                            connection.get("federation_policy_id"),
                        ),
                        ("subject_token", token.as_str()),
                    ]),
                &[&token],
            )?
        }
        ("huggingface", "token_exchange") => {
            let secret = connection.get("client_secret");
            read_json(
                http.post(endpoint(paths, &format!("{HF}/token"))?)
                    .basic_auth(connection.get("client_id"), Some(secret))
                    .form(&[
                        ("grant_type", EXCHANGE),
                        (
                            "subject_token_type",
                            "urn:huggingface:token-type:user-email",
                        ),
                        ("subject_token", connection.get("member_email")),
                        ("scope", HF_SCOPE),
                    ]),
                &[secret],
            )?
        }
        (_, "client_credentials") => {
            let mut form = vec![
                ("grant_type", "client_credentials"),
                ("client_id", connection.get("client_id")),
                ("client_secret", connection.get("client_secret")),
            ];
            if !connection.get("scope").is_empty() {
                form.push(("scope", connection.get("scope")));
            }
            read_json(
                http.post(endpoint(paths, connection.get("token_url"))?)
                    .form(&form),
                &[connection.get("client_secret")],
            )?
        }
        (id, _) => {
            let mut form = vec![
                ("grant_type", "refresh_token"),
                ("client_id", connection.client_id.as_str()),
                ("refresh_token", connection.refresh_token.as_str()),
            ];
            let url = if id == "openai" {
                form.push(("resource", OPENAI_RESOURCE));
                OPENAI_TOKEN
            } else {
                connection.get("token_url")
            };
            read_json(
                http.post(endpoint(paths, url)?).form(&form),
                &[&connection.refresh_token],
            )?
        }
    };
    keep_tokens(connection, &tokens)
}

/// Ends a renewable session at the provider.
pub(crate) fn revoke(paths: &AppPaths, preset: &Preset, connection: &Connection) -> Result<()> {
    if !matches!(connection.method.as_str(), "oauth" | "device") {
        return Ok(());
    }
    let (url, token, hint) = match preset.id {
        "openai" if !connection.refresh_token.is_empty() => (
            text(&discovery(paths)?, "/revocation_endpoint").to_string(),
            connection.refresh_token.as_str(),
            "refresh_token",
        ),
        "nanogpt" if !connection.access_token.is_empty() => (
            "https://nano-gpt.com/oauth/revoke".to_string(),
            connection.access_token.as_str(),
            "access_token",
        ),
        "huggingface" if !connection.refresh_token.is_empty() => (
            format!("{HF}/revoke"),
            connection.refresh_token.as_str(),
            "refresh_token",
        ),
        "huggingface" if !connection.access_token.is_empty() => (
            format!("{HF}/revoke"),
            connection.access_token.as_str(),
            "access_token",
        ),
        _ => return Ok(()),
    };
    let response = quick()?
        .post(endpoint(paths, &url)?)
        .form(&[
            ("token", token),
            ("token_type_hint", hint),
            ("client_id", connection.client_id.as_str()),
        ])
        .send()
        .map_err(http_error)?;
    let status = response.status().as_u16();
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(failure(
            status,
            &response.text().unwrap_or_default(),
            &[token],
        ))
    }
}

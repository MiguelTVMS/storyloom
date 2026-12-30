use super::*;
use crate::store;

static SERIAL: Mutex<()> = Mutex::new(());

fn home() -> (MutexGuard<'static, ()>, tempfile::TempDir, AppPaths) {
    let guard = lock(&SERIAL);
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::from_home(dir.path());
    (guard, dir, paths)
}

fn open(paths: &AppPaths) -> McpAccessView {
    act(paths, McpAccessAction::Enable { enabled: true }).unwrap()
}

fn server(paths: &AppPaths) -> Arc<Server> {
    registry().servers.get(&paths.home).unwrap().clone()
}

fn raw(port: u16, request: &str) -> String {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let _ = stream.write_all(request.as_bytes());
    let _ = stream.shutdown(Shutdown::Write);
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer
}

fn post(port: u16, headers: &str, body: &str) -> String {
    let request = format!("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{headers}\r\n{body}");
    raw(port, &request)
}

fn rpc(view: &McpAccessView, message: Value) -> reqwest::blocking::Response {
    reqwest::blocking::Client::builder()
        .no_proxy()
        .build()
        .unwrap()
        .post(&view.url)
        .bearer_auth(&view.token)
        .header("accept", "application/json, text/event-stream")
        .header("content-type", "application/json")
        .body(message.to_string())
        .send()
        .unwrap()
}

fn ask(view: &McpAccessView, method: &str, params: Value) -> Value {
    let response = rpc(
        view,
        json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}),
    );
    assert_eq!(response.status(), 200);
    let answer: Value = serde_json::from_str(&response.text().unwrap()).unwrap();
    assert_eq!(answer["id"], 7);
    answer
}

fn tool(view: &McpAccessView, name: &str, arguments: Value) -> (String, bool) {
    let answer = ask(
        view,
        "tools/call",
        json!({"name": name, "arguments": arguments}),
    );
    let result = &answer["result"];
    (
        result["content"][0]["text"].as_str().unwrap().to_string(),
        result["isError"].as_bool().unwrap(),
    )
}

fn exchange(server: &Server, request: &str) -> (Reply, String) {
    let mut reader = request.as_bytes();
    let mut written = Vec::new();
    let answer = server
        .answer(&mut reader, &mut written)
        .unwrap_or_else(|refused| refused);
    (answer, String::from_utf8(written).unwrap())
}

fn authorized(server: &Server, extra: &str, body: &str) -> String {
    let token = lock(&server.token).clone();
    format!(
        "POST /mcp?x=1 HTTP/1.1\r\nHost: localhost:{}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\n{extra}\r\n{body}",
        server.port
    )
}

#[test]
fn access_is_off_until_turned_on_and_closes_when_turned_off() {
    let (_guard, _dir, paths) = home();
    resume(&paths).unwrap();
    let off = act(&paths, McpAccessAction::Read).unwrap();
    assert!(!off.enabled && !off.running && off.url.is_empty() && off.token.is_empty());
    assert!(!store_path(&paths).exists());
    assert!(act(&paths, McpAccessAction::NewToken).is_err());

    let on = open(&paths);
    assert!(on.enabled && on.running);
    assert_eq!(on.name, "storyloom");
    assert_eq!(on.token.len(), 32);
    let port = server(&paths).port;
    assert_eq!(on.url, format!("http://127.0.0.1:{port}/mcp"));
    assert_eq!(open(&paths).url, on.url);

    let initialized = ask(&on, "initialize", json!({"protocolVersion": "2025-06-18"}));
    assert_eq!(initialized["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(
        ask(&on, "initialize", json!({}))["result"]["protocolVersion"],
        PROTOCOLS[0]
    );
    let noted = rpc(
        &on,
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    );
    assert_eq!(noted.status(), 202);
    assert_eq!(ask(&on, "ping", json!({}))["result"], json!({}));
    assert_eq!(rpc(&on, Value::Null).status(), 200);
    assert_eq!(
        rpc(&on, json!({"jsonrpc": "2.0", "id": 1, "result": {}})).status(),
        202
    );

    let renewed = act(&paths, McpAccessAction::NewToken).unwrap();
    assert_ne!(renewed.token, on.token);
    assert_eq!(rpc(&on, json!({"id": 1, "method": "ping"})).status(), 401);
    assert_eq!(
        rpc(&renewed, json!({"id": 1, "method": "ping"})).status(),
        200
    );

    shutdown(&paths);
    let paused = act(&paths, McpAccessAction::Read).unwrap();
    assert!(paused.enabled && !paused.running);
    assert_eq!(paused.url, on.url);
    resume(&paths).unwrap();
    let resumed = act(&paths, McpAccessAction::Read).unwrap();
    assert!(resumed.running);
    assert_eq!(resumed.token, renewed.token);

    let live = server(&paths);
    let later = act(&paths, McpAccessAction::Enable { enabled: false }).unwrap();
    assert!(!later.enabled && !later.running && later.token.is_empty());
    assert!(!registry().servers.contains_key(&paths.home));
    let body = r#"{"id":1,"method":"ping"}"#;
    let (closed, _) = exchange(
        &live,
        &authorized(&live, &format!("Content-Length: {}\r\n", body.len()), body),
    );
    assert_eq!(closed.status, 503);
    let call = json!({"id": 1, "method": "tools/call", "params": {"name": "list_profiles"}});
    assert_eq!(live.handle(&call).unwrap()["error"]["code"], -32000);
    resume(&paths).unwrap();
    assert!(!act(&paths, McpAccessAction::Read).unwrap().running);
}

#[test]
fn external_tools_run_the_app_controls() {
    let (_guard, _dir, paths) = home();
    let on = open(&paths);
    let listed = ask(&on, "tools/list", json!({}));
    let listed = listed["result"]["tools"].as_array().unwrap();
    assert_eq!(listed.len(), mcp::tool_schemas().len());
    let find = |name: &str| {
        listed
            .iter()
            .find(|item| item["name"] == name)
            .unwrap()
            .clone()
    };
    assert_eq!(find("status")["inputSchema"]["type"], "object");
    assert_eq!(
        find("read_help")["inputSchema"]["properties"]["language"]["enum"],
        serde_json::json!(crate::i18n::ids())
    );
    for key in [
        "image_safety_enabled",
        "image_safety_rules",
        "reference_photo_rule",
    ] {
        assert!(
            find("save_settings")["inputSchema"]["properties"]
                .get(key)
                .is_none(),
            "{key}"
        );
    }
    assert_eq!(
        find("save_settings")["inputSchema"]["properties"]["use_mock"]["type"],
        "boolean"
    );
    assert_eq!(
        find("save_settings")["inputSchema"]["properties"]["window_x"]["type"][1],
        "integer"
    );
    assert_eq!(
        find("delete_profile")["annotations"]["destructiveHint"],
        true
    );
    assert!(!find("delete_profile")["description"]
        .as_str()
        .unwrap()
        .contains(ASKED_FIRST));

    let (saved, failed) = tool(&on, "save_profile", json!({"kind": "user", "name": "Ana"}));
    assert!(!failed, "{saved}");
    let id = serde_json::from_str::<Value>(&saved).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(tool(&on, "list_profiles", json!({})).0.contains("Ana"));
    let none = ask(&on, "tools/call", json!({"name": "list_profiles"}));
    assert_eq!(none["result"]["isError"], false);
    assert!(
        tool(
            &on,
            "delete_setup",
            json!({"id": "missing", "confirm": true})
        )
        .1
    );

    let (asked, failed) = tool(&on, "delete_profile", json!({"id": id}));
    assert!(!failed && asked.contains("confirm"));
    let waiting: i64 = store::open(&paths)
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM meta WHERE key = 'helper_pending'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(waiting, 0);
    assert!(tool(&on, "list_profiles", json!({})).0.contains("Ana"));
    assert_eq!(
        tool(&on, "delete_profile", json!({"id": id, "confirm": true})).0,
        "deleted"
    );
    assert!(
        tool(
            &on,
            "delete_setup",
            json!({"id": "missing", "confirm": true, "parts": []})
        )
        .1
    );

    let (status, _) = tool(&on, "mcp_access_status", json!({}));
    assert!(status.contains(&on.url) && status.contains("storyloom://settings/mcp/mcp_access"));
    assert!(!status.contains(&on.token));
    let (off, failed) = tool(
        &on,
        "set_mcp_access",
        json!({"enabled": false, "confirm": true}),
    );
    assert!(!failed, "{off}");
    assert!(!act(&paths, McpAccessAction::Read).unwrap().running);

    let runtime = default_factory(&paths)();
    assert!(mcp::call(&runtime, "set_mcp_access", &json!({}), true).is_err());
    assert!(
        mcp::call(&runtime, "set_mcp_access", &json!({"enabled": true}), false)
            .unwrap()
            .contains("confirm")
    );
    mcp::call(&runtime, "set_mcp_access", &json!({"enabled": true}), true).unwrap();
    let again = act(&paths, McpAccessAction::Read).unwrap();
    assert!(again.running);
    assert_eq!(
        ask(&again, "tools/call", json!({"name": "nope"}))["error"]["code"],
        -32602
    );
    assert_eq!(
        ask(&again, "resources/list", json!({}))["error"]["code"],
        -32601
    );
    shutdown_all();
    assert!(!act(&paths, McpAccessAction::Read).unwrap().running);
}

#[test]
fn only_local_authorized_requests_are_served() {
    let (_guard, _dir, paths) = home();
    open(&paths);
    let live = server(&paths);
    let port = live.port;
    let token = lock(&live.token).clone();
    let status = |request: &str| exchange(&live, request).0.status;
    let host = format!("Host: 127.0.0.1:{port}\r\n");
    let auth = format!("Authorization: Bearer {token}\r\n");
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let length = format!("Content-Length: {}\r\n", ping.len());

    for broken in [
        "",
        "GET\r\n",
        "GET / FTP/1.0\r\n\r\n",
        "GET / HTTP/1.1\r\nbad\r\n\r\n",
        "GET / HTTP/1.1\r\n",
    ] {
        assert_eq!(status(broken), 400, "{broken:?}");
    }
    assert_eq!(
        status(&format!(
            "POST /mcp HTTP/1.1\r\nHost: evil.test:{port}\r\n{auth}\r\n"
        )),
        403
    );
    assert_eq!(
        status(&format!(
            "POST /mcp HTTP/1.1\r\n{host}Origin: https://evil.test\r\n{auth}\r\n"
        )),
        403
    );
    assert_eq!(
        status(&format!("POST /other HTTP/1.1\r\n{host}{auth}\r\n")),
        404
    );
    assert_eq!(status(&format!("POST /mcp HTTP/1.1\r\n{host}\r\n")), 401);
    assert_eq!(
        status(&format!(
            "POST /mcp HTTP/1.1\r\n{host}Authorization: Bearer wrong\r\n\r\n"
        )),
        401
    );
    assert_eq!(
        status(&format!("GET /mcp HTTP/1.1\r\n{host}{auth}\r\n")),
        405
    );
    assert_eq!(
        status(&format!(
            "POST /mcp HTTP/1.1\r\n{host}{auth}Content-Type: text/plain\r\n\r\n"
        )),
        415
    );
    assert!(!same_secret("", ""));

    assert_eq!(status(&authorized(&live, "", "")), 411);
    assert_eq!(
        status(&authorized(
            &live,
            &format!("Content-Length: {}\r\n", BODY_LIMIT + 1),
            ""
        )),
        413
    );
    assert_eq!(
        status(&authorized(&live, "Content-Length: 5\r\n", "{}")),
        400
    );
    assert_eq!(
        status(&authorized(&live, "Content-Length: 1\r\n", "{")),
        400
    );

    let (answer, written) = exchange(
        &live,
        &authorized(
            &live,
            &format!("Expect: 100-continue\r\nOrigin: http://localhost:{port}\r\n{length}"),
            ping,
        ),
    );
    assert_eq!(answer.status, 200);
    assert!(written.contains("100 Continue"));

    let chunked = "Transfer-Encoding: chunked\r\n";
    let chunks = format!("{:x}\r\n{ping}\r\n0\r\n\r\n", ping.len());
    assert_eq!(status(&authorized(&live, chunked, &chunks)), 200);
    assert_eq!(status(&authorized(&live, chunked, "zz\r\n")), 400);

    let batch = format!("[{ping},{ping}]");
    let (answer, _) = exchange(
        &live,
        &authorized(
            &live,
            &format!("Content-Length: {}\r\n", batch.len()),
            &batch,
        ),
    );
    assert_eq!(
        serde_json::from_str::<Value>(&answer.body)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let quiet = r#"[{"method":"notifications/initialized"}]"#;
    assert_eq!(
        status(&authorized(
            &live,
            &format!("Content-Length: {}\r\n", quiet.len()),
            quiet
        )),
        202
    );

    assert!(post(port, "", "").starts_with("HTTP/1.1 401"));
    let stream = format!("GET /mcp HTTP/1.1\r\n{host}{auth}\r\n");
    assert!(raw(port, &stream).contains("Allow: POST"));

    while live.connections.load(Ordering::SeqCst) > 0 {
        std::thread::yield_now();
    }
    live.connections.store(MAX_CONNECTIONS, Ordering::SeqCst);
    assert_eq!(post(port, "", ""), "");
    live.connections.store(0, Ordering::SeqCst);
    shutdown(&paths);
}

#[test]
fn a_taken_port_moves_and_damaged_files_are_reported() {
    let (_guard, _dir, paths) = home();
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let busy = taken.local_addr().unwrap().port();
    assert_ne!(bind(busy).unwrap().local_addr().unwrap().port(), busy);
    write_store(
        &paths,
        &Stored {
            enabled: true,
            token: String::new(),
            port: busy,
        },
    )
    .unwrap();
    resume(&paths).unwrap();
    let view = act(&paths, McpAccessAction::Read).unwrap();
    assert!(view.running && !view.token.is_empty());
    assert!(!view.url.contains(&format!(":{busy}/")));
    shutdown(&paths);

    std::fs::write(store_path(&paths), "{").unwrap();
    assert!(act(&paths, McpAccessAction::Read).is_err());
    std::fs::remove_file(store_path(&paths)).unwrap();
    std::fs::create_dir(store_path(&paths)).unwrap();
    assert!(read_store(&paths).is_err());
}

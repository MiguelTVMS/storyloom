use assert_cmd::Command;
use predicates::prelude::*;
use storyloom_core::i18n::{self, keys::core::names, Arg};
use storyloom_core::paths::AppPaths;
use storyloom_core::settings::app_locale;
use tempfile::tempdir;

#[test]
fn help_and_status_work_with_isolated_home() {
    let dir = tempdir().unwrap();
    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("help")
        .assert()
        .success()
        .stdout(predicate::str::contains("storyloom smoke"))
        .stdout(predicate::str::contains("models search"))
        .stdout(predicate::str::contains("storyloom stop"))
        .stdout(predicate::str::contains("--stream"))
        .stdout(predicate::str::contains("storyloom image"))
        .stdout(predicate::str::contains("storyloom transcribe"))
        .stdout(predicate::str::contains("storyloom profiles"))
        .stdout(predicate::str::contains("storyloom chats send"))
        .stdout(predicate::str::contains("storyloom chats edit"))
        .stdout(predicate::str::contains("storyloom chats rollback"))
        .stdout(predicate::str::contains("storyloom memories"))
        .stdout(predicate::str::contains("storyloom chats search"))
        .stdout(predicate::str::contains("storyloom mock"))
        .stdout(predicate::str::contains("storyloom appearance"))
        .stdout(predicate::str::contains("storyloom language"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("status")
        .assert()
        .success()
        .stdout(predicate::str::contains("preferred_format"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["device", "cpu"])
        .assert()
        .success()
        .stdout(predicate::str::contains("cpu"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["appearance", "dark"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ocean"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["appearance", "light"])
        .assert()
        .success()
        .stdout(predicate::str::contains("porcelain"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["appearance", "forest"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown appearance"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("appearance")
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: storyloom appearance"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["language", "pt-BR"])
        .assert()
        .success()
        .stdout(predicate::str::contains("pt-BR"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["language", "fr"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown language"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("language")
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: storyloom language"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["language", "auto"])
        .assert()
        .success()
        .stdout(predicate::str::contains("system"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("nope")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown command"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("storyloom detect"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("--help")
        .assert()
        .success();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("detect")
        .assert()
        .success()
        .stdout(predicate::str::contains("cpu_brand"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("runners")
        .assert()
        .success()
        .stdout(predicate::str::contains("llama.cpp"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("models")
        .assert()
        .success()
        .stdout(predicate::str::contains("smollm2"))
        .stdout(predicate::str::contains("smollm-135m-instruct-mlx-4bit"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("device")
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: storyloom device"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["runners", "install"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: storyloom runners install"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["runners", "install", "missing-runner"])
        .assert()
        .failure();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["models", "download", "missing-model"])
        .assert()
        .failure();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["models", "installed"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[]"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["models", "search"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: storyloom models search"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["models", "search", "tiny", "--format", "onnx"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown format"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["models", "download", "--repo", "bad"])
        .assert()
        .failure();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "generate",
            "--prompt",
            "Hello",
            "--model",
            "smollm2-135m-instruct-q4",
        ])
        .assert()
        .failure();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "generate",
            "--stream",
            "--prompt",
            "Hello",
            "--model",
            "smollm2-135m-instruct-q4",
        ])
        .assert()
        .failure();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("stop")
        .assert()
        .success()
        .stdout(predicate::str::contains("stopped"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["image", "--prompt", "apple"])
        .assert()
        .failure();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["audio", "--text", "Hello"])
        .assert()
        .failure();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("attach")
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: storyloom attach"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "attach",
            "--file",
            dir.path().join("missing.png").to_str().unwrap(),
        ])
        .assert()
        .failure();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("transcribe")
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: storyloom transcribe"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .arg("profiles")
        .assert()
        .success()
        .stdout(predicate::str::contains("[]"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["profiles", "save", "--name", "Miguel"])
        .assert()
        .failure();

    let user = Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "profiles",
            "save",
            "--kind",
            "user",
            "--name",
            "Miguel",
            "--description",
            "a traveler",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let user: serde_json::Value = serde_json::from_slice(&user).unwrap();
    let ai = Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "profiles", "save", "--kind", "ai", "--name", "Mara", "--tone", "warm",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let ai: serde_json::Value = serde_json::from_slice(&ai).unwrap();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["setups", "save", "--name", "Smoke"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: storyloom setups save"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "setups",
            "save",
            "--name",
            "Smoke",
            "--model",
            "missing",
            "--temperature",
            "nope",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--temperature must be a number"));

    let locale = app_locale(&AppPaths::from_home(dir.path()));
    let chat_name = i18n::format(
        locale,
        names::CHAT,
        &[("user", Arg::from("Miguel")), ("ai", Arg::from("Mara"))],
    );
    let chat = Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "chats",
            "start",
            "--user",
            user["id"].as_str().unwrap(),
            "--ai",
            ai["id"].as_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(chat_name))
        .get_output()
        .stdout
        .clone();
    let chat: serde_json::Value = serde_json::from_slice(&chat).unwrap();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "chats",
            "rename",
            "--id",
            chat["id"].as_str().unwrap(),
            "--name",
            "Harbor",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Harbor"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["chats", "show", "--id", chat["id"].as_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Harbor"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "chats",
            "send",
            "--id",
            chat["id"].as_str().unwrap(),
            "--text",
            "Hello",
        ])
        .assert()
        .failure();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .env("STORYLOOM_MOCK_DELAY_MS", "0")
        .arg("mock")
        .assert()
        .success()
        .stdout(predicate::str::contains("use_mock"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .env("STORYLOOM_MOCK_DELAY_MS", "0")
        .args([
            "chats",
            "send",
            "--id",
            chat["id"].as_str().unwrap(),
            "--text",
            "Hello",
            "--stream",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("mock local model"));

    let shown = Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["chats", "show", "--id", chat["id"].as_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let shown: serde_json::Value = serde_json::from_slice(&shown).unwrap();
    let message_id = shown["messages"][0]["id"].as_str().unwrap();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "chats",
            "edit",
            "--id",
            chat["id"].as_str().unwrap(),
            "--message",
            message_id,
            "--text",
            "Hello harbor",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Hello harbor"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "chats",
            "branch",
            "--id",
            chat["id"].as_str().unwrap(),
            "--message",
            message_id,
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("branch"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "chats",
            "rollback",
            "--id",
            chat["id"].as_str().unwrap(),
            "--message",
            message_id,
        ])
        .assert()
        .success();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .env("STORYLOOM_MOCK_DELAY_MS", "0")
        .args([
            "chats",
            "regenerate",
            "--id",
            chat["id"].as_str().unwrap(),
            "--stream",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("mock local model"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["chats", "start"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("usage: storyloom chats start"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["profiles", "nope"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown profiles command"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "memories",
            "save",
            "--chat",
            chat["id"].as_str().unwrap(),
            "--text",
            "Mara keeps a lantern.",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("lantern"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["memories", "list", "--chat", chat["id"].as_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("lantern"));

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args([
            "chats",
            "search",
            "--query",
            "harbor",
            "--id",
            chat["id"].as_str().unwrap(),
        ])
        .assert()
        .success();

    Command::cargo_bin("storyloom")
        .unwrap()
        .env("STORYLOOM_HOME", dir.path())
        .args(["profiles", "copy", "--id", ai["id"].as_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("copy"));
}

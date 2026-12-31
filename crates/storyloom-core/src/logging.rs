//! Local JSON Lines diagnostics shared by the desktop, CLI, MCP, and core.
use std::fmt::Display;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::paths::AppPaths;

const MIB: u64 = 1024 * 1024;
const MAX_RECORD_BYTES: usize = MIB as usize - 1;
pub(crate) const MIN_LOG_MIB: u32 = 2;
pub(crate) const MAX_LOG_MIB: u32 = 1024;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// The most verbose severity retained by the local log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

pub(crate) const fn enabled_by_default() -> bool {
    true
}

pub(crate) const fn default_log_max_mib() -> u32 {
    16
}

pub(crate) fn is_setting(key: &str) -> bool {
    matches!(
        key,
        "logging_enabled" | "log_level" | "log_disable_privacy" | "log_max_mib"
    )
}

// Read only these fields. Invalid settings fail closed for content logging.
#[derive(Deserialize)]
struct Policy {
    #[serde(default = "enabled_by_default")]
    logging_enabled: bool,
    #[serde(default)]
    log_level: LogLevel,
    #[serde(default)]
    log_disable_privacy: bool,
    #[serde(default = "default_log_max_mib")]
    log_max_mib: u32,
}

impl Policy {
    fn load(paths: &AppPaths) -> Self {
        File::open(paths.settings_path())
            .ok()
            .and_then(|file| serde_json::from_reader(BufReader::new(file)).ok())
            .unwrap_or(Self {
                logging_enabled: enabled_by_default(),
                log_level: LogLevel::default(),
                log_disable_privacy: false,
                log_max_mib: default_log_max_mib(),
            })
    }
}

#[derive(Serialize)]
struct Record<'a, T> {
    #[serde(flatten)]
    metadata: Metadata<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<T>,
}

#[derive(Serialize)]
struct Metadata<'a> {
    timestamp_ms: u128,
    pid: u32,
    component: &'a str,
    operation: &'a str,
    phase: &'a str,
    level: LogLevel,
    id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    elapsed_ms: Option<u128>,
}

struct BoundedRecord(Vec<u8>);

impl Write for BoundedRecord {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.len() > MAX_RECORD_BYTES - self.0.len() {
            return Err(io::Error::other("log record exceeds size limit"));
        }
        self.0.write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn open_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

fn remove_if_present(path: &std::path::Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn append(paths: &AppPaths, line: &[u8], limit: u64) -> io::Result<()> {
    let dir = paths.home.join("logs");
    let mut create = fs::DirBuilder::new();
    create.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        create.mode(0o700);
    }
    create.create(&dir)?;

    // Lock a separate file so rotation and appends are serialized across processes.
    let lock = open_file().read(true).open(dir.join("storyloom.lock"))?;
    lock.lock()?;
    let current = dir.join("storyloom.jsonl");
    let previous = dir.join("storyloom.previous.jsonl");
    if previous.metadata().is_ok_and(|info| info.len() > limit) {
        remove_if_present(&previous)?;
    }
    match fs::metadata(&current) {
        Ok(info) if info.len() > limit => remove_if_present(&current)?,
        Ok(info) if info.len() + line.len() as u64 + 1 > limit => {
            remove_if_present(&previous)?;
            fs::rename(&current, previous)?;
        }
        Ok(_) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }
    let mut file = open_file().open(current)?;
    file.write_all(line)?;
    file.write_all(b"\n")
}

fn write<T: Serialize>(paths: &AppPaths, policy: Policy, mut record: Record<'_, T>) {
    if !policy.logging_enabled || record.metadata.level > policy.log_level {
        return;
    }
    if !policy.log_disable_privacy {
        record.detail = None;
    }
    let mut line = BoundedRecord(Vec::new());
    if serde_json::to_writer(&mut line, &record).is_err() {
        let fallback = Record {
            detail: Some("omitted: payload could not be serialized within the log record limit"),
            metadata: record.metadata,
        };
        line.0.clear();
        if serde_json::to_writer(&mut line, &fallback).is_err() {
            return;
        }
    }
    // Diagnostics are best effort. A full disk or unavailable directory must
    // not change the result of an application operation or write to stdout.
    let limit = u64::from(policy.log_max_mib.clamp(MIN_LOG_MIB, MAX_LOG_MIB)) * MIB / 2;
    let _ = append(paths, &line.0, limit);
}

struct ErrorDetail<'a, E>(&'a E);

impl<E: Display> Serialize for ErrorDetail<'_, E> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self.0)
    }
}

#[must_use]
pub struct Operation<'a> {
    paths: &'a AppPaths,
    component: &'static str,
    name: &'a str,
    id: u64,
    started: Instant,
}

impl<'a> Operation<'a> {
    pub fn start<T: Serialize>(
        paths: &'a AppPaths,
        component: &'static str,
        name: &'a str,
        detail: Option<T>,
    ) -> Self {
        let operation = standalone(paths, component, name);
        operation.record(LogLevel::Info, "start", None, detail);
        operation
    }

    fn record<T: Serialize>(
        &self,
        level: LogLevel,
        phase: &str,
        elapsed_ms: Option<u128>,
        detail: Option<T>,
    ) {
        self.record_with_policy(Policy::load(self.paths), level, phase, elapsed_ms, detail);
    }

    fn record_with_policy<T: Serialize>(
        &self,
        policy: Policy,
        level: LogLevel,
        phase: &str,
        elapsed_ms: Option<u128>,
        detail: Option<T>,
    ) {
        write(
            self.paths,
            policy,
            Record {
                metadata: Metadata {
                    timestamp_ms: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis(),
                    pid: std::process::id(),
                    component: self.component,
                    operation: self.name,
                    phase,
                    level,
                    id: self.id,
                    elapsed_ms,
                },
                detail,
            },
        );
    }

    pub fn finish<T: Serialize, E: Display>(self, result: &Result<T, E>) {
        let elapsed = Some(self.started.elapsed().as_millis());
        match result {
            Ok(value) => self.record(LogLevel::Info, "success", elapsed, Some(value)),
            Err(error) => self.record(LogLevel::Error, "error", elapsed, Some(ErrorDetail(error))),
        }
    }

    pub fn finish_metadata(self, success: bool) {
        let (level, phase) = outcome(success);
        self.record(
            level,
            phase,
            Some(self.started.elapsed().as_millis()),
            None::<()>,
        );
    }
}

pub fn event<T: Serialize>(
    paths: &AppPaths,
    component: &'static str,
    name: &str,
    level: LogLevel,
    phase: &'static str,
    detail: Option<T>,
) {
    standalone(paths, component, name).record(level, phase, None, detail);
}

fn standalone<'a>(paths: &'a AppPaths, component: &'static str, name: &'a str) -> Operation<'a> {
    Operation {
        paths,
        component,
        name,
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        started: Instant::now(),
    }
}

fn outcome(success: bool) -> (LogLevel, &'static str) {
    if success {
        (LogLevel::Info, "success")
    } else {
        (LogLevel::Error, "error")
    }
}

fn desktop_activity_level(command: &str) -> LogLevel {
    match command {
        "machine_stats" | "download_status" | "image_generation_status" | "embedding_error" => {
            LogLevel::Trace
        }
        _ => LogLevel::Info,
    }
}

pub fn desktop_request(paths: &AppPaths, command: &str, detail: Option<&serde_json::Value>) {
    event(
        paths,
        "desktop",
        command,
        desktop_activity_level(command),
        "request",
        detail,
    );
}

pub fn desktop_reply(
    paths: &AppPaths,
    command: &str,
    success: bool,
    detail: Option<&serde_json::Value>,
) {
    let policy = Policy::load(paths);
    if !success || policy.log_disable_privacy {
        let level = if success {
            desktop_activity_level(command)
        } else {
            LogLevel::Error
        };
        let phase = outcome(success).1;
        standalone(paths, "desktop", command)
            .record_with_policy(policy, level, phase, None, detail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Runtime, Settings};
    use serde_json::{json, Value};

    fn entries(paths: &AppPaths) -> Vec<Value> {
        fs::read_to_string(paths.home.join("logs/storyloom.jsonl"))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn settings_apply_to_new_events_without_exposing_private_details_by_default() {
        let home = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(home.path());
        let request = "Private prompt\nwith a second line";
        let reply = Ok::<_, io::Error>("Private answer");
        let failure = Err::<(), _>(io::Error::other("Private file path"));

        Operation::start(&paths, "model", "text", Some(request)).finish(&reply);
        Operation::start(&paths, "model", "text", Some(request)).finish(&failure);
        let private = entries(&paths);
        assert_eq!(private.len(), 4);
        assert_eq!(private[0]["id"], private[1]["id"]);
        assert_eq!(private[1]["phase"], "success");
        assert_eq!(private[3]["phase"], "error");
        assert!(private.iter().all(|entry| entry.get("detail").is_none()));

        let mut settings = Settings {
            log_disable_privacy: true,
            ..Settings::default()
        };
        settings.save(&paths).unwrap();
        Operation::start(&paths, "model", "text", Some(request)).finish(&reply);
        Operation::start(&paths, "model", "text", Some(request)).finish(&failure);
        assert_eq!(entries(&paths)[4]["detail"], request);
        assert_eq!(entries(&paths)[5]["detail"], "Private answer");
        assert_eq!(entries(&paths)[7]["detail"], "Private file path");

        settings.log_disable_privacy = false;
        settings.save(&paths).unwrap();
        Operation::start(&paths, "model", "text", Some(request)).finish(&reply);
        assert!(entries(&paths)[8].get("detail").is_none());
        assert!(entries(&paths)[9].get("detail").is_none());

        settings.logging_enabled = false;
        settings.save(&paths).unwrap();
        Operation::start(&paths, "model", "text", Some(request)).finish(&reply);
        assert_eq!(entries(&paths).len(), 10);
    }

    #[test]
    fn thresholds_filter_events_independently_of_content_privacy() {
        let levels = [
            LogLevel::Error,
            LogLevel::Warn,
            LogLevel::Info,
            LogLevel::Debug,
            LogLevel::Trace,
        ];
        for (index, log_level) in levels.into_iter().enumerate() {
            for log_disable_privacy in [false, true] {
                let home = tempfile::tempdir().unwrap();
                let paths = AppPaths::from_home(home.path());
                Settings {
                    log_level,
                    log_disable_privacy,
                    ..Settings::default()
                }
                .save(&paths)
                .unwrap();

                for level in levels {
                    event(
                        &paths,
                        "model",
                        "text",
                        level,
                        "test",
                        Some("private prompt"),
                    );
                }
                let log = entries(&paths);
                assert_eq!(
                    log.iter()
                        .map(|record| &record["level"])
                        .collect::<Vec<_>>(),
                    json!(&levels[..=index])
                        .as_array()
                        .unwrap()
                        .iter()
                        .collect::<Vec<_>>()
                );
                for record in log {
                    if log_disable_privacy {
                        assert_eq!(record["detail"], "private prompt");
                    } else {
                        assert!(record.get("detail").is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn desktop_polling_is_trace_and_poll_failures_are_error() {
        let home = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(home.path());
        let payload = json!("private path");
        desktop_request(&paths, "download_status", Some(&payload));
        desktop_reply(&paths, "download_status", false, Some(&payload));
        assert_eq!(entries(&paths).len(), 1);
        assert_eq!(entries(&paths)[0]["level"], "error");

        Settings {
            log_level: LogLevel::Trace,
            ..Settings::default()
        }
        .save(&paths)
        .unwrap();
        desktop_request(&paths, "download_status", Some(&payload));
        let log = entries(&paths);
        assert_eq!(log[1]["level"], "trace");
        assert!(log.iter().all(|record| record.get("detail").is_none()));
    }

    #[test]
    fn rotation_keeps_one_archive_and_enforces_a_lower_cap_on_write() {
        let home = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(home.path());
        let dir = paths.home.join("logs");
        append(&paths, b"oldest", 8).unwrap();
        append(&paths, b"older", 8).unwrap();
        append(&paths, b"new", 8).unwrap();
        assert_eq!(fs::read(dir.join("storyloom.jsonl")).unwrap(), b"new\n");
        assert_eq!(
            fs::read(dir.join("storyloom.previous.jsonl")).unwrap(),
            b"older\n"
        );

        append(&paths, b"x", 3).unwrap();
        assert_eq!(fs::read(dir.join("storyloom.jsonl")).unwrap(), b"x\n");
        assert!(!dir.join("storyloom.previous.jsonl").exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
                0o700
            );
            let log = dir.join("storyloom.jsonl");
            assert_eq!(
                fs::metadata(log).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn oversized_payload_keeps_the_record_without_the_payload() {
        let home = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(home.path());
        Settings {
            log_disable_privacy: true,
            ..Settings::default()
        }
        .save(&paths)
        .unwrap();
        event(
            &paths,
            "model",
            "oversized",
            LogLevel::Info,
            "start",
            Some("x".repeat(MAX_RECORD_BYTES)),
        );
        let log = entries(&paths);
        assert_eq!(log[0]["operation"], "oversized");
        assert!(log[0]["detail"].as_str().unwrap().starts_with("omitted:"));
    }

    #[test]
    fn mcp_cannot_change_logging_settings_and_credentials_stay_out_of_logs() {
        let home = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(home.path());
        Settings {
            log_disable_privacy: true,
            ..Settings::default()
        }
        .save(&paths)
        .unwrap();
        let runtime = Runtime::with_parts(
            paths.clone(),
            Box::new(crate::hardware::SystemProbe),
            Box::new(crate::fetch::HttpDownloader),
            Box::new(crate::runners::StdProcessRunner),
        );
        for field in [
            "log_disable_privacy",
            "logging_enabled",
            "log_max_mib",
            "log_level",
        ] {
            assert!(
                crate::mcp::call(&runtime, "save_settings", &json!({(field): false}), true)
                    .unwrap_err()
                    .to_string()
                    .contains(field)
            );
        }
        crate::mcp::call(
            &runtime,
            "save_settings",
            &json!({"brave_api_key": "do-not-log-this-key"}),
            true,
        )
        .unwrap();
        let result = crate::mcp::call(&runtime, "get_settings", &json!({}), false).unwrap();
        assert!(!result.contains("log_disable_privacy"));
        assert!(!result.contains("log_level"));
        assert!(!entries(&paths)
            .iter()
            .any(|entry| entry.to_string().contains("do-not-log-this-key")));
        assert!(runtime.settings().unwrap().log_disable_privacy);
    }
}

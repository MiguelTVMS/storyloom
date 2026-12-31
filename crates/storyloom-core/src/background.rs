use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::paths::AppPaths;
use crate::settings::Settings;
use crate::setups::ModelSetup;

pub const MEMORY_SEPARATOR: &str = "STORYLOOM_MEMORY_RESULT";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Turn {
    pub user_id: Option<String>,
    pub reply_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryTask {
    pub chat_id: String,
    pub persona_id: String,
    pub model_id: String,
    pub settings: Settings,
    pub setup: ModelSetup,
    pub turns: Vec<Turn>,
    pub summary_sources: Vec<String>,
    pub cleanup: bool,
}

impl MemoryTask {
    fn merge(&mut self, newer: MemoryTask) {
        self.turns.extend(newer.turns);
        for id in newer.summary_sources {
            if !self.summary_sources.contains(&id) {
                self.summary_sources.push(id);
            }
        }
        self.cleanup |= newer.cleanup;
        self.model_id = newer.model_id;
        self.settings = newer.settings;
        self.setup = newer.setup;
    }
}

#[derive(Default)]
struct Queue {
    home: Option<PathBuf>,
    pending: Vec<MemoryTask>,
    running: Option<MemoryTask>,
    worker: bool,
    last_added: Option<Instant>,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    home: None,
    pending: Vec::new(),
    running: None,
    worker: false,
    last_added: None,
});
static CHANGED: Condvar = Condvar::new();

fn lock() -> std::sync::MutexGuard<'static, Queue> {
    QUEUE.lock().unwrap_or_else(|poison| poison.into_inner())
}

fn file(home: &std::path::Path) -> PathBuf {
    home.join("pending-memory.json")
}

fn persist(queue: &Queue) {
    let Some(home) = queue.home.as_ref() else {
        return;
    };
    let mut saved = Vec::new();
    if let Some(running) = &queue.running {
        saved.push(running.clone());
    }
    saved.extend(queue.pending.iter().cloned());
    let path = file(home);
    if saved.is_empty() {
        let _ = std::fs::remove_file(path);
    } else if let Ok(data) = serde_json::to_vec(&saved) {
        let temp = path.with_extension("json.tmp");
        if std::fs::write(&temp, data).is_ok() {
            let _ = std::fs::rename(temp, path);
        }
    }
}

fn add(pending: &mut Vec<MemoryTask>, task: MemoryTask) {
    if let Some(existing) = pending
        .iter_mut()
        .find(|item| item.chat_id == task.chat_id && item.persona_id == task.persona_id)
    {
        existing.merge(task);
    } else {
        pending.push(task);
    }
}

pub fn start(paths: &AppPaths) {
    let mut queue = lock();
    if queue.home.is_none() {
        queue.home = Some(paths.home.clone());
        if let Ok(data) = std::fs::read(file(&paths.home)) {
            if let Ok(saved) = serde_json::from_slice::<Vec<MemoryTask>>(&data) {
                for task in saved {
                    add(&mut queue.pending, task);
                }
            }
        }
    }
    spawn(&mut queue);
}

pub fn enqueue(paths: &AppPaths, task: MemoryTask) {
    let mut queue = lock();
    if queue.home.is_none() {
        queue.home = Some(paths.home.clone());
    }
    add(&mut queue.pending, task);
    queue.last_added = Some(Instant::now());
    persist(&queue);
    spawn(&mut queue);
    CHANGED.notify_all();
}

pub fn pending() -> bool {
    let queue = lock();
    queue.running.is_some() || !queue.pending.is_empty()
}

fn spawn(queue: &mut Queue) {
    if queue.worker || queue.pending.is_empty() || crate::scheduler::shutting_down() {
        return;
    }
    queue.worker = true;
    std::thread::spawn(worker);
}

fn gpu_busy() -> bool {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/sbin/ioreg")
            .args(["-r", "-d", "1", "-c", "IOAccelerator"])
            .output()
            .ok()
            .and_then(|output| {
                crate::machine_stats::parse_ioreg_gpu(&String::from_utf8_lossy(&output.stdout))
            })
            .is_some_and(|usage| usage >= 80)
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

fn worker() {
    let _background = crate::scheduler::BackgroundScope::enter();
    loop {
        let (home, task) = {
            let mut queue = lock();
            loop {
                if crate::scheduler::shutting_down() || queue.pending.is_empty() {
                    queue.worker = false;
                    return;
                }
                let settling = queue
                    .last_added
                    .is_some_and(|time| time.elapsed() < Duration::from_secs(1));
                if !settling && !crate::scheduler::foreground_busy() {
                    break;
                }
                queue = CHANGED
                    .wait_timeout(queue, Duration::from_millis(100))
                    .unwrap_or_else(|poison| poison.into_inner())
                    .0;
            }
            let task = queue.pending.remove(0);
            queue.running = Some(task.clone());
            (queue.home.clone().unwrap_or_default(), task)
        };

        // Leave queued memory work persisted while another workload needs the machine.
        let hardware = crate::hardware::detect(&crate::hardware::SystemProbe);
        while !crate::scheduler::shutting_down()
            && (crate::scheduler::foreground_busy()
                || crate::resources::available_memory(hardware.ram_bytes).is_some_and(|free| {
                    free <= crate::resources::desktop_reserve(hardware.ram_bytes)
                })
                || gpu_busy())
        {
            std::thread::sleep(Duration::from_secs(2));
        }

        if crate::scheduler::shutting_down() {
            // The running task is still in the persisted queue for the next launch.
            lock().worker = false;
            return;
        }
        let paths = AppPaths::from_home(home);
        let runtime = crate::app::Runtime::with_parts(
            paths,
            Box::new(crate::hardware::SystemProbe),
            Box::new(crate::fetch::HttpDownloader),
            Box::new(crate::runners::StdProcessRunner),
        );
        let mut task = task;
        let log = crate::logging::Operation::start(
            &runtime.paths,
            "background",
            "memory_update",
            Some((&task.chat_id, &task.persona_id, &task.model_id)),
        );
        let result = runtime.run_combined_memory(&mut task);
        log.finish(&result);
        let mut queue = lock();
        queue.running = None;
        match result {
            Err(err)
                if err.to_string() == crate::scheduler::PREEMPTED
                    || crate::scheduler::shutting_down() =>
            {
                // Keep this task ahead of newer turns for the same conversation.
                if let Some(index) = queue.pending.iter().position(|item| {
                    item.chat_id == task.chat_id && item.persona_id == task.persona_id
                }) {
                    let newer = queue.pending.remove(index);
                    task.merge(newer);
                }
                queue.pending.insert(0, task);
            }
            Err(err) => eprintln!("background memory update failed: {err}"),
            Ok(()) => {}
        }
        persist(&queue);
    }
}

pub fn save_progress(task: &MemoryTask) {
    let mut queue = lock();
    if queue.running.is_some() {
        queue.running = Some(task.clone());
        persist(&queue);
    }
}

pub fn split_combined(output: &str) -> (String, Option<String>) {
    match output.split_once(MEMORY_SEPARATOR) {
        Some((summary, memories)) if !summary.trim().is_empty() => {
            let summary = summary.trim();
            let summary = summary.strip_prefix("SUMMARY:").unwrap_or(summary).trim();
            (summary.to_string(), Some(memories.trim().to_string()))
        }
        _ => (output.trim().to_string(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_summary_from_memory_updates() {
        assert_eq!(
            split_combined("SUMMARY: They met at the harbor.\nSTORYLOOM_MEMORY_RESULT\nNEW FACT: Ana lives in Porto."),
            (
                "They met at the harbor.".into(),
                Some("NEW FACT: Ana lives in Porto.".into())
            )
        );
        assert_eq!(
            split_combined(" They met at the harbor. "),
            ("They met at the harbor.".into(), None)
        );
        assert_eq!(
            split_combined("STORYLOOM_MEMORY_RESULT\nNONE"),
            ("STORYLOOM_MEMORY_RESULT\nNONE".into(), None)
        );
    }
}

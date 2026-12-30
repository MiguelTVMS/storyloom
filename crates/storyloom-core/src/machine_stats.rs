use std::process::Command;
#[cfg(any(test, target_os = "linux", target_os = "windows"))]
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::hardware::{detect, SystemProbe};
use crate::resident::{held_snapshot, process_rss_bytes};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MachineStats {
    pub app_memory_bytes: Option<u64>,
    pub app_cpu_percent: Option<f32>,
    pub free_memory_bytes: Option<u64>,
    pub total_memory_bytes: Option<u64>,
    pub cpu_percent: Option<u8>,
    pub cpu_user_percent: Option<f32>,
    pub cpu_system_percent: Option<f32>,
    pub gpu_percent: Option<u8>,
    pub gpu_name: Option<String>,
    pub loaded_models: u32,
    pub loaded_model_ids: Vec<String>,
    pub model_memory_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTicks {
    pub idle: u64,
    pub total: u64,
}

#[cfg(any(test, target_os = "linux", target_os = "windows"))]
static PREVIOUS_CPU: Mutex<Option<CpuTicks>> = Mutex::new(None);

pub fn collect_machine_stats() -> MachineStats {
    static HARDWARE: std::sync::OnceLock<crate::hardware::HardwareInfo> =
        std::sync::OnceLock::new();
    let hardware = HARDWARE.get_or_init(|| detect(&SystemProbe));
    // Reading the sidebar must never wait for an MLX generation or evict an active runner.
    let held = held_snapshot();
    let loaded: Vec<_> = (held.pid != 0)
        .then_some(held.model_id)
        .into_iter()
        .collect();
    let mut stats = MachineStats {
        app_memory_bytes: None,
        app_cpu_percent: None,
        free_memory_bytes: None,
        total_memory_bytes: (hardware.ram_bytes > 0).then_some(hardware.ram_bytes),
        cpu_percent: None,
        cpu_user_percent: None,
        cpu_system_percent: None,
        gpu_percent: None,
        gpu_name: hardware.gpu.as_ref().map(|gpu| gpu.name.clone()),
        loaded_models: loaded.len() as u32,
        loaded_model_ids: loaded,
        model_memory_bytes: if held.pid == 0 {
            0
        } else {
            process_rss_bytes(held.pid).unwrap_or(0)
        },
    };
    fill_platform_stats(&mut stats);
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if let Some((bytes, cpu)) = app_resources() {
        stats.app_memory_bytes = Some(bytes);
        stats.app_cpu_percent = Some(cpu);
    }
    stats
}

// Only request numeric columns. Exclude the sampler from the process tree.
// RSS is approximate because pages shared between runners may be counted twice.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn app_resources() -> Option<(u64, f32)> {
    use std::process::Stdio;
    let ps = Command::new("ps")
        .env("LC_ALL", "C")
        .args(["-A", "-o", "pid=,ppid=,rss=,pcpu="])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let sampler = ps.id();
    let output = ps.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    let cpus = std::thread::available_parallelism().ok()?.get();
    process_totals(
        std::str::from_utf8(&output.stdout).ok()?,
        std::process::id(),
        sampler,
        cpus,
    )
}

#[cfg(any(test, target_os = "linux", target_os = "macos"))]
fn process_totals(rows: &str, root: u32, sampler: u32, cpus: usize) -> Option<(u64, f32)> {
    use std::collections::{HashMap, HashSet};
    let mut children = HashMap::<u32, Vec<u32>>::new();
    let mut readings = HashMap::new();
    for line in rows.lines() {
        let mut fields = line.split_whitespace();
        let mut next = || fields.next().unwrap_or_default();
        if let (Ok(pid), Ok(parent), Ok(kb), Ok(cpu)) = (
            next().parse::<u32>(),
            next().parse::<u32>(),
            next().parse::<u64>(),
            next().parse::<f32>(),
        ) {
            if pid == sampler || !cpu.is_finite() {
                continue;
            }
            children.entry(parent).or_default().push(pid);
            readings.insert(pid, (kb, cpu));
        }
    }
    let mut todo = vec![root];
    let mut seen = HashSet::new();
    let (mut rss, mut cpu) = (0u64, 0.0);
    while let Some(pid) = todo.pop() {
        if !seen.insert(pid) {
            continue;
        }
        let (kb, percent) = readings.get(&pid)?;
        rss = rss.checked_add(*kb)?;
        cpu += percent;
        if let Some(ids) = children.get(&pid) {
            todo.extend(ids);
        }
    }
    Some((
        rss.checked_mul(1024)?,
        (cpu / cpus.max(1) as f32).clamp(0.0, 100.0),
    ))
}

fn fill_platform_stats(stats: &mut MachineStats) {
    #[cfg(target_os = "macos")]
    fill_macos(stats);
    #[cfg(target_os = "linux")]
    fill_linux(stats);
    #[cfg(target_os = "windows")]
    fill_windows(stats);
}

#[cfg(target_os = "macos")]
fn fill_macos(stats: &mut MachineStats) {
    if let Some(top) = command_text("top", &["-l", "1", "-n", "0"]) {
        if let Some(cpu) = parse_macos_cpu(&top) {
            stats.cpu_percent = Some(cpu.busy);
            stats.cpu_user_percent = Some(cpu.user);
            stats.cpu_system_percent = Some(cpu.system);
        }
        if stats.free_memory_bytes.is_none() {
            stats.free_memory_bytes = parse_macos_unused_memory(&top);
        }
    }
    if let Some((free, _)) = crate::resources::mac_pages() {
        stats.free_memory_bytes = Some(free);
    }
    if stats.total_memory_bytes.is_none() {
        stats.total_memory_bytes =
            command_text("sysctl", &["-n", "hw.memsize"]).and_then(|text| text.trim().parse().ok());
    }
    if let Some(ioreg) = command_text("ioreg", &["-r", "-d", "1", "-c", "IOAccelerator"]) {
        stats.gpu_percent = parse_ioreg_gpu(&ioreg);
    }
}

#[cfg(target_os = "linux")]
fn fill_linux(stats: &mut MachineStats) {
    if let Ok(mem) = std::fs::read_to_string("/proc/meminfo") {
        let parsed = parse_linux_memory(&mem);
        stats.free_memory_bytes = parsed.0.or(stats.free_memory_bytes);
        stats.total_memory_bytes = parsed.1.or(stats.total_memory_bytes);
    }
    if let Ok(stat) = std::fs::read_to_string("/proc/stat") {
        if let Some(ticks) = parse_linux_cpu(&stat) {
            stats.cpu_percent = cpu_percent_since_last(ticks);
        }
    }
    if let Some(text) = command_text(
        "nvidia-smi",
        &[
            "--query-gpu=utilization.gpu",
            "--format=csv,noheader,nounits",
        ],
    ) {
        stats.gpu_percent = parse_percent_token(&text);
    }
}

#[cfg(target_os = "windows")]
fn fill_windows(stats: &mut MachineStats) {
    if let Some((free, total)) = crate::hardware::windows_memory() {
        stats.free_memory_bytes = Some(free);
        stats.total_memory_bytes = Some(total);
    }
    if let Some((idle, total)) = crate::hardware::windows_cpu_ticks() {
        stats.cpu_percent = cpu_percent_since_last(CpuTicks { idle, total });
    }
    if let Some(text) = command_text(
        "nvidia-smi",
        &[
            "--query-gpu=name,utilization.gpu",
            "--format=csv,noheader,nounits",
        ],
    ) {
        let parsed = parse_nvidia_utilization(&text);
        if stats.gpu_name.is_none() {
            stats.gpu_name = parsed.1;
        }
        stats.gpu_percent = parsed.0.or(stats.gpu_percent);
    }
}

fn command_text(program: &str, args: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MacCpu {
    pub user: f32,
    pub system: f32,
    pub idle: f32,
    pub busy: u8,
}

pub fn parse_macos_cpu(text: &str) -> Option<MacCpu> {
    let line = text.lines().find(|line| line.contains("CPU usage:"))?;
    let user = percent_after(line, "user")?;
    let system = percent_after(line, "sys")?;
    let idle = percent_after(line, "idle")?;
    let busy = (100.0 - idle).clamp(0.0, 100.0).round() as u8;
    Some(MacCpu {
        user,
        system,
        idle,
        busy,
    })
}

pub fn parse_macos_unused_memory(text: &str) -> Option<u64> {
    let line = text.lines().find(|line| line.contains("PhysMem:"))?;
    let unused = line.split(',').find(|part| part.contains("unused"))?;
    parse_size_token(unused)
}

pub fn parse_vm_stat_free(text: &str, page_size: u64) -> Option<u64> {
    if page_size == 0 {
        return None;
    }
    let free = page_count(text, "Pages free:")?;
    let speculative = page_count(text, "Pages speculative:").unwrap_or(0);
    Some(free.saturating_add(speculative).saturating_mul(page_size))
}

pub fn parse_ioreg_gpu(text: &str) -> Option<u8> {
    let marker = "\"Device Utilization %\"=";
    let start = text.find(marker)? + marker.len();
    let digits: String = text[start..]
        .chars()
        .take_while(|ch| ch.is_ascii_digit())
        .collect();
    digits.parse().ok().map(|value: u16| value.min(100) as u8)
}

pub fn parse_linux_memory(text: &str) -> (Option<u64>, Option<u64>) {
    let available = kib_field(text, "MemAvailable:").or_else(|| kib_field(text, "MemFree:"));
    let total = kib_field(text, "MemTotal:");
    (available, total)
}

pub fn parse_linux_cpu(text: &str) -> Option<CpuTicks> {
    let line = text.lines().find(|line| line.starts_with("cpu "))?;
    let values: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|part| part.parse().ok())
        .collect();
    if values.len() < 4 {
        return None;
    }
    let idle = values[3].saturating_add(*values.get(4).unwrap_or(&0));
    let total = values.iter().copied().sum();
    Some(CpuTicks { idle, total })
}

pub fn cpu_percent_between(previous: CpuTicks, current: CpuTicks) -> Option<u8> {
    let total = current.total.saturating_sub(previous.total);
    let idle = current.idle.saturating_sub(previous.idle);
    if total == 0 {
        return None;
    }
    let busy = total.saturating_sub(idle);
    Some(((busy.saturating_mul(100)) / total).min(100) as u8)
}

pub fn parse_windows_stats(text: &str) -> WindowsStats {
    let mut parsed = WindowsStats {
        free: None,
        total: None,
        cpu: None,
    };
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(text.lines().next().unwrap_or(""))
    {
        parsed.free = value
            .get("FreePhysicalMemory")
            .and_then(|item| item.as_u64())
            .map(|kib| kib.saturating_mul(1024));
        parsed.total = value
            .get("TotalVisibleMemorySize")
            .and_then(|item| item.as_u64())
            .map(|kib| kib.saturating_mul(1024));
    }
    if let Some(line) = text.lines().nth(1) {
        parsed.cpu = line
            .trim()
            .parse::<f32>()
            .ok()
            .map(|value| value.clamp(0.0, 100.0).round() as u8);
    }
    parsed
}

pub fn parse_nvidia_utilization(text: &str) -> (Option<u8>, Option<String>) {
    let mut best: Option<(u8, String)> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split(',').map(str::trim);
        let first = parts.next().unwrap_or("");
        let second = parts.next();
        let (name, percent_text) = match second {
            Some(percent) => (first, percent),
            None => ("", first),
        };
        let Some(percent) = percent_text
            .trim_end_matches('%')
            .parse::<f32>()
            .ok()
            .map(|value| value.clamp(0.0, 100.0).round() as u8)
        else {
            continue;
        };
        match &best {
            Some((best_percent, _)) if *best_percent >= percent => {}
            _ => best = Some((percent, name.to_string())),
        }
    }
    match best {
        Some((percent, name)) => (Some(percent), (!name.is_empty()).then_some(name)),
        None => (None, None),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowsStats {
    pub free: Option<u64>,
    pub total: Option<u64>,
    pub cpu: Option<u8>,
}

#[cfg(any(test, target_os = "linux", target_os = "windows"))]
fn cpu_percent_since_last(current: CpuTicks) -> Option<u8> {
    let mut previous = PREVIOUS_CPU.lock().ok()?;
    let percent = previous.and_then(|last| cpu_percent_between(last, current));
    *previous = Some(current);
    percent
}

fn percent_after(line: &str, label: &str) -> Option<f32> {
    let index = line.find(label)?;
    let before = &line[..index];
    let token = before.split_whitespace().last()?;
    token.trim_end_matches('%').parse().ok()
}

fn page_count(text: &str, label: &str) -> Option<u64> {
    let line = text.lines().find(|line| line.contains(label))?;
    line.split(':')
        .nth(1)?
        .trim()
        .trim_end_matches('.')
        .parse()
        .ok()
}

fn kib_field(text: &str, label: &str) -> Option<u64> {
    let line = text.lines().find(|line| line.starts_with(label))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib.saturating_mul(1024))
}

#[cfg(any(test, target_os = "linux"))]
fn parse_percent_token(text: &str) -> Option<u8> {
    text.split_whitespace()
        .next()?
        .trim_end_matches('%')
        .parse::<f32>()
        .ok()
        .map(|value| value.clamp(0.0, 100.0).round() as u8)
}

fn parse_size_token(text: &str) -> Option<u64> {
    let token = text
        .split_whitespace()
        .find(|part| part.chars().next().is_some_and(|ch| ch.is_ascii_digit()))?;
    let number: f64 = token
        .trim_end_matches(|ch: char| ch.is_ascii_alphabetic())
        .parse()
        .ok()?;
    let unit = token.chars().last().unwrap_or('B').to_ascii_uppercase();
    let scale = match unit {
        'K' => 1024.0,
        'M' => 1024.0 * 1024.0,
        'G' => 1024.0 * 1024.0 * 1024.0,
        'T' => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    Some((number * scale) as u64)
}

#[cfg(test)]
mod tests {
    #[test]
    fn app_stats_include_runner_descendants_and_exclude_the_probe() {
        let rows = "3 2 100 80.0
                    1 0 300 10
                    2 1 200 30
                    4 1 900 60
                    5 0 400 20";
        assert_eq!(
            super::process_totals(rows, 1, 4, 4),
            Some((600 * 1024, 30.0))
        );
        assert_eq!(super::process_totals(rows, 9, 4, 4), None);
    }

    use super::*;

    #[test]
    fn reads_mac_cpu_memory_and_gpu_text() {
        let top = "CPU usage: 13.70% user, 15.23% sys, 71.6% idle\nPhysMem: 96G used (7504M wired), 31G unused.\n";
        let cpu = parse_macos_cpu(top).unwrap();
        assert_eq!(cpu.busy, 28);
        assert_eq!(cpu.user, 13.70);
        assert_eq!(
            parse_macos_unused_memory(top),
            Some(31 * 1024 * 1024 * 1024)
        );
        let vm = "Pages free: 10.\nPages speculative: 2.\n";
        assert_eq!(parse_vm_stat_free(vm, 16384), Some(12 * 16384));
        assert_eq!(parse_vm_stat_free(vm, 0), None);
        assert_eq!(
            parse_ioreg_gpu(r#""Device Utilization %"=18,"Renderer Utilization %"=9"#),
            Some(18)
        );
        assert_eq!(parse_macos_cpu("no cpu"), None);
        assert_eq!(parse_macos_cpu("CPU usage: 1% user"), None);
        assert_eq!(parse_ioreg_gpu("no gpu"), None);
        assert_eq!(parse_ioreg_gpu(r#""Device Utilization %"="#), None);
        assert_eq!(parse_macos_unused_memory("no memory"), None);
        assert_eq!(parse_macos_unused_memory("PhysMem: 4G used."), None);
        assert_eq!(parse_vm_stat_free("Pages active: 1.", 16384), None);
        assert_eq!(
            parse_macos_unused_memory("PhysMem: 512M unused."),
            Some(512 * 1024 * 1024)
        );
        assert_eq!(
            parse_macos_unused_memory("PhysMem: 64K unused."),
            Some(64 * 1024)
        );
        assert_eq!(
            parse_macos_unused_memory("PhysMem: 2T unused."),
            Some(2 * 1024 * 1024 * 1024 * 1024)
        );
        assert_eq!(parse_macos_unused_memory("PhysMem: 128 unused."), Some(128));
    }

    #[test]
    fn reads_linux_and_windows_stats() {
        let mem = "MemTotal:       1000 kB\nMemAvailable:    250 kB\n";
        assert_eq!(
            parse_linux_memory(mem),
            (Some(250 * 1024), Some(1000 * 1024))
        );
        let first = parse_linux_cpu("cpu  10 0 10 80 0 0 0 0\n").unwrap();
        let second = parse_linux_cpu("cpu  20 0 20 110 0 0 0 0\n").unwrap();
        assert_eq!(cpu_percent_between(first, second), Some(40));
        assert_eq!(cpu_percent_between(first, first), None);
        assert!(parse_linux_cpu("intr 1").is_none());
        let windows = parse_windows_stats(
            "{\"FreePhysicalMemory\":2048,\"TotalVisibleMemorySize\":8192}\n12.4\n",
        );
        assert_eq!(windows.free, Some(2048 * 1024));
        assert_eq!(windows.total, Some(8192 * 1024));
        assert_eq!(windows.cpu, Some(12));
        assert_eq!(parse_percent_token("33 %"), Some(33));
        assert_eq!(
            parse_linux_memory("MemTotal: 8 kB\nMemFree: 3 kB\n"),
            (Some(3 * 1024), Some(8 * 1024))
        );
        assert_eq!(parse_linux_memory("nothing"), (None, None));
        assert!(parse_linux_cpu("cpu  1 2").is_none());
        let empty = parse_windows_stats("not-json\n");
        assert_eq!(empty.free, None);
        assert_eq!(empty.cpu, None);
        assert_eq!(parse_percent_token(""), None);
        let gpu = parse_nvidia_utilization("NVIDIA GeForce RTX 5090, 12\nNVIDIA B, 40\n");
        assert_eq!(gpu, (Some(40), Some("NVIDIA B".into())));
        assert_eq!(parse_nvidia_utilization("7\n"), (Some(7), None));
        assert_eq!(parse_nvidia_utilization(""), (None, None));
    }

    #[test]
    fn collects_live_machine_stats() {
        let stats = collect_machine_stats();
        assert!(stats.total_memory_bytes.unwrap_or(0) > 0);
        assert!(stats.loaded_models as usize == stats.loaded_model_ids.len());
        if let Some(cpu) = stats.cpu_percent {
            assert!(cpu <= 100);
        }
        if let Some(gpu) = stats.gpu_percent {
            assert!(gpu <= 100);
        }
        let _ = cpu_percent_since_last(CpuTicks { idle: 1, total: 2 });
        #[cfg(windows)]
        {
            std::thread::sleep(std::time::Duration::from_millis(30));
            let again = collect_machine_stats();
            assert!(again.free_memory_bytes.unwrap_or(0) > 0);
            assert!(again.cpu_percent.is_some());
            assert!(again.gpu_percent.is_some());
            assert!(again
                .gpu_name
                .as_deref()
                .is_some_and(|name| !name.is_empty()));
        }
    }
}

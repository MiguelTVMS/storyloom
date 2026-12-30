use std::path::Path;
use std::process::Child;
#[cfg(any(unix, test))]
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[cfg(unix)]
use rustix::process::{kill_process, kill_process_group, Pid, Signal};

use crate::paths::AppPaths;

static OWNED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

pub fn remember(pid: u32) {
    if pid == 0 {
        return;
    }
    if let Ok(mut owned) = OWNED.lock() {
        if !owned.contains(&pid) {
            owned.push(pid);
        }
    }
    #[cfg(windows)]
    windows_assign_job(pid);
    watch_parent(std::process::id(), pid);
}

pub fn forget(pid: u32) {
    crate::scheduler::detach_process(pid);
    if let Ok(mut owned) = OWNED.lock() {
        owned.retain(|item| *item != pid);
    }
}

pub fn release_owned() {
    let pids = OWNED
        .lock()
        .map(|mut owned| std::mem::take(&mut *owned))
        .unwrap_or_default();
    for pid in pids {
        kill_tree(pid);
    }
}

pub fn kill_tree(pid: u32) {
    if pid == 0 {
        return;
    }
    crate::scheduler::detach_process(pid);
    #[cfg(unix)]
    {
        let Some(target) = signal_target(pid) else {
            return;
        };
        for signal in [Signal::TERM, Signal::KILL] {
            let _ = kill_process_group(target, signal);
            let _ = kill_process(target, signal);
            if signal == Signal::TERM {
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
        }
    }
    #[cfg(windows)]
    {
        windows_kill_tree(pid);
    }
}

/// Accepts only pids that name one process group. Signaling group 0 hits the
/// caller and group 1 hits every process the caller may signal.
#[cfg(unix)]
fn signal_target(pid: u32) -> Option<Pid> {
    if pid <= 1 {
        return None;
    }
    Pid::from_raw(i32::try_from(pid).ok()?)
}

pub fn stop_child(child: &mut Child) {
    let pid = child.id();
    kill_tree(pid);
    let _ = child.kill();
}

pub fn kill_child(child: &mut Child) {
    let pid = child.id();
    stop_child(child);
    let _ = child.wait();
    forget(pid);
}

pub fn watch_parent(parent: u32, child: u32) {
    #[cfg(unix)]
    {
        if parent == 0 || signal_target(child).is_none() || parent == child {
            return;
        }
        let script = r#"
parent="$1"
child="$2"
while kill -0 "$parent" 2>/dev/null && kill -0 "$child" 2>/dev/null; do
  sleep 0.3
done
if ! kill -0 "$parent" 2>/dev/null && kill -0 "$child" 2>/dev/null; then
  kill -TERM "-$child" 2>/dev/null || true
  kill -TERM "$child" 2>/dev/null || true
  sleep 0.2
  kill -KILL "-$child" 2>/dev/null || true
  kill -KILL "$child" 2>/dev/null || true
fi
"#;
        let _ = Command::new("/bin/sh")
            .args([
                "-c",
                script,
                "storyloom-parent-watch",
                &parent.to_string(),
                &child.to_string(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    #[cfg(windows)]
    {
        if parent == 0 || child == 0 || parent == child {
            return;
        }
        std::thread::spawn(move || {
            while process_alive(parent) && process_alive(child) {
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            if !process_alive(parent) && process_alive(child) {
                kill_tree(child);
            }
        });
    }
}

pub fn reap_orphans(paths: &AppPaths) {
    #[cfg(unix)]
    {
        let home = paths.home.to_string_lossy().to_string();
        if home.is_empty() {
            return;
        }
        let Ok(output) = Command::new("/bin/ps")
            .args(["-axo", "pid=,ppid=,command="])
            .output()
        else {
            return;
        };
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let Some((pid, parent, command)) = split_ps_line(line) else {
                continue;
            };
            if parent != 1 || pid == std::process::id() {
                continue;
            }
            if orphan_belongs_to_app(command, &home) {
                kill_tree(pid);
            }
        }
    }
    #[cfg(windows)]
    {
        windows_reap_orphans(paths);
    }
}

fn orphan_belongs_to_app(command: &str, home: &str) -> bool {
    let command = normalize_orphan_text(command);
    let home = normalize_orphan_text(home);
    if command.contains("storyloom-parent-watch") {
        return true;
    }
    if home.is_empty() || !command.contains(&home) {
        return false;
    }
    let runners = normalize_orphan_text(&Path::new(&home).join("runners").to_string_lossy());
    let models = normalize_orphan_text(&Path::new(&home).join("models").to_string_lossy());
    command.contains(&runners) || command.contains(&models)
}

fn normalize_orphan_text(value: &str) -> String {
    #[cfg(windows)]
    {
        value.replace('/', "\\").to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        value.to_string()
    }
}

#[cfg(unix)]
fn split_ps_line(line: &str) -> Option<(u32, u32, &str)> {
    let line = line.trim();
    let mut parts = line.split_whitespace();
    let pid = parts.next()?.parse().ok()?;
    let parent = parts.next()?.parse().ok()?;
    let command = line
        .find(parts.next()?)
        .map(|index| &line[index..])
        .unwrap_or("");
    Some((pid, parent, command))
}

pub fn process_alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        let Ok(output) = Command::new("/bin/ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
        else {
            return false;
        };
        let stat = String::from_utf8_lossy(&output.stdout);
        let stat = stat.trim();
        !stat.is_empty() && !stat.starts_with('Z')
    }
    #[cfg(windows)]
    {
        windows_process_alive(pid)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        false
    }
}

#[cfg(windows)]
static JOB: Mutex<Option<isize>> = Mutex::new(None);

#[cfg(windows)]
fn windows_job() -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use windows_sys::Win32::System::JobObjects::{
        CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    let mut slot = JOB.lock().ok()?;
    if let Some(raw) = *slot {
        return Some(raw as windows_sys::Win32::Foundation::HANDLE);
    }
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return None;
        }
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
        {
            windows_sys::Win32::Foundation::CloseHandle(job);
            return None;
        }
        *slot = Some(job as isize);
        Some(job)
    }
}

#[cfg(windows)]
fn windows_assign_job(pid: u32) {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
    };

    let Some(job) = windows_job() else {
        return;
    };
    unsafe {
        let process: HANDLE = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
        if process.is_null() {
            return;
        }
        let _ = AssignProcessToJobObject(job, process);
        CloseHandle(process);
    }
}

#[cfg(windows)]
fn windows_process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    if pid == 0 {
        return false;
    }
    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok != 0 && code == 259
    }
}

#[cfg(windows)]
fn windows_kill_tree(pid: u32) {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    for child in windows_children(pid) {
        windows_kill_tree(child);
    }
    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle.is_null() {
            return;
        }
        let _ = TerminateProcess(handle, 1);
        CloseHandle(handle);
    }
}

#[cfg(windows)]
fn windows_children(parent: u32) -> Vec<u32> {
    windows_processes()
        .into_iter()
        .filter(|(_, ppid, _)| *ppid == parent)
        .map(|(pid, _, _)| pid)
        .collect()
}

#[cfg(windows)]
fn windows_processes() -> Vec<(u32, u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut rows = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return rows;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..PROCESSENTRY32W::default()
        };
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let name = String::from_utf16_lossy(
                    &entry
                        .szExeFile
                        .iter()
                        .copied()
                        .take_while(|unit| *unit != 0)
                        .collect::<Vec<_>>(),
                );
                rows.push((entry.th32ProcessID, entry.th32ParentProcessID, name));
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
    }
    rows
}

#[cfg(windows)]
fn windows_image_path(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let ok =
            QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        if ok == 0 {
            None
        } else {
            Some(String::from_utf16_lossy(&buffer[..size as usize]))
        }
    }
}

#[cfg(windows)]
fn windows_reap_orphans(paths: &AppPaths) {
    let home = paths.home.to_string_lossy().to_string();
    if home.is_empty() {
        return;
    }
    let self_pid = std::process::id();
    for (pid, parent, _) in windows_processes() {
        if pid == 0 || pid == self_pid {
            continue;
        }
        if process_alive(parent) {
            continue;
        }
        let command = windows_image_path(pid).unwrap_or_default();
        if orphan_belongs_to_app(&command, &home) {
            kill_tree(pid);
        }
    }
}

#[cfg(test)]
pub(crate) static TEST_PROCESS_LOCK: std::sync::RwLock<()> = std::sync::RwLock::new(());

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::io::{BufRead, BufReader};
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;
    use std::time::{Duration, Instant};

    fn spawn_sleeper() -> Child {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            let mut command = Command::new("/bin/sleep");
            command.arg("30");
            command.process_group(0);
            command.spawn().unwrap()
        }
        #[cfg(windows)]
        {
            Command::new("ping")
                .args(["-n", "30", "127.0.0.1"])
                .stdout(Stdio::null())
                .spawn()
                .unwrap()
        }
    }

    fn wait_until_dead(pid: u32) {
        let start = Instant::now();
        while process_alive(pid) {
            if start.elapsed() > Duration::from_secs(3) {
                panic!("process {pid} stayed alive");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn parent_death_stops_the_watched_child() {
        let mut parent = spawn_sleeper();
        let mut child = spawn_sleeper();
        let child_pid = child.id();
        watch_parent(parent.id(), child_pid);
        assert!(process_alive(child_pid));
        let _ = parent.kill();
        let _ = parent.wait();
        wait_until_dead(child_pid);
        let _ = child.wait();
    }

    #[test]
    fn release_owned_stops_a_remembered_child() {
        let _guard = TEST_PROCESS_LOCK
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut child = spawn_sleeper();
        let pid = child.id();
        remember(pid);
        release_owned();
        wait_until_dead(pid);
        let _ = child.wait();
        assert!(!process_alive(pid));
    }

    #[cfg(unix)]
    #[test]
    fn kill_tree_stops_only_the_target_process_group() {
        for invalid in [0, 1, u32::MAX] {
            assert_eq!(signal_target(invalid), None);
        }

        let mut leader = Command::new("/bin/sh")
            .args(["-c", "/bin/sleep 30 & echo $!; wait"])
            .stdout(Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(leader.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let member: u32 = line.trim().parse().unwrap();
        let mut other_group = spawn_sleeper();
        let mut same_group = Command::new("/bin/sleep").arg("30").spawn().unwrap();

        kill_tree(leader.id());
        let _ = leader.wait();
        wait_until_dead(member);

        // A pid that leads no group stops only that process.
        let mut neighbor = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        kill_tree(neighbor.id());
        let _ = neighbor.wait();

        assert!(other_group.try_wait().unwrap().is_none());
        assert!(same_group.try_wait().unwrap().is_none());
        for bystander in [&mut other_group, &mut same_group] {
            let _ = bystander.kill();
            let _ = bystander.wait();
        }
    }

    #[cfg(unix)]
    #[test]
    fn reap_stops_an_orphaned_runner_and_leaves_a_live_child() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let runner_dir = paths.runners_dir().join("llama.cpp");
        std::fs::create_dir_all(&runner_dir).unwrap();
        let binary = runner_dir.join("llama-server");
        std::fs::write(&binary, "#!/bin/sh\n/bin/sleep 30\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut orphan = Command::new("/bin/sh")
            .args(["-c", &format!("\"{}\" 30 &", binary.display())])
            .spawn()
            .unwrap();
        let _ = orphan.wait();
        let orphan_pid = find_command(&binary.to_string_lossy()).expect("orphan started");
        assert_eq!(parent_of(orphan_pid), Some(1));

        let mut live = Command::new(&binary).arg("30").spawn().unwrap();
        reap_orphans(&paths);
        wait_until_dead(orphan_pid);
        assert!(process_alive(live.id()));
        let _ = live.kill();
        let _ = live.wait();
    }

    #[cfg(unix)]
    #[test]
    fn ps_lines_and_foreign_commands_are_ignored() {
        let (pid, parent, command) =
            split_ps_line("  42  1 /tmp/storyloom/runners/llama-server -m model").unwrap();
        assert_eq!((pid, parent), (42, 1));
        assert!(command.contains("llama-server"));
        assert!(split_ps_line("not a process").is_none());
        assert!(orphan_belongs_to_app(
            "/Users/me/Library/Application Support/storyloom/runners/llama.cpp/llama-server -m model",
            "/Users/me/Library/Application Support/storyloom"
        ));
        assert!(!orphan_belongs_to_app(
            "/bin/sleep 30",
            "/Users/me/Library/Application Support/storyloom"
        ));
        assert!(orphan_belongs_to_app(
            "sh -c storyloom-parent-watch",
            "/tmp/home"
        ));
        kill_tree(0);
        forget(0);
        remember(0);
    }

    #[cfg(windows)]
    #[test]
    fn windows_reap_stops_an_orphaned_runner_and_leaves_a_live_child() {
        let _guard = TEST_PROCESS_LOCK
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let runner_dir = paths.runners_dir().join("llama.cpp");
        std::fs::create_dir_all(&runner_dir).unwrap();
        let binary = runner_dir.join("llama-server.exe");
        std::fs::copy(r"C:\Windows\System32\ping.exe", &binary).unwrap();

        let mut launcher = Command::new("cmd")
            .args([
                "/C",
                "start",
                "",
                &binary.to_string_lossy(),
                "-n",
                "30",
                "127.0.0.1",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let _ = launcher.wait();
        let orphan_pid = wait_for_image(&binary).expect("orphan started");
        assert!(!process_alive(
            windows_processes()
                .into_iter()
                .find(|(pid, _, _)| *pid == orphan_pid)
                .map(|(_, parent, _)| parent)
                .unwrap_or(0)
        ));

        let mut live = Command::new(&binary)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        reap_orphans(&paths);
        wait_until_dead(orphan_pid);
        assert!(process_alive(live.id()));
        let _ = live.kill();
        let _ = live.wait();
        assert!(orphan_belongs_to_app(
            &binary.to_string_lossy(),
            &paths.home.to_string_lossy()
        ));
        assert!(!orphan_belongs_to_app(
            r"C:\Windows\System32\ping.exe",
            &paths.home.to_string_lossy()
        ));
    }

    #[cfg(windows)]
    fn wait_for_image(binary: &Path) -> Option<u32> {
        let needle = binary.to_string_lossy().to_ascii_lowercase();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            for (pid, _, _) in windows_processes() {
                if windows_image_path(pid)
                    .map(|path| path.to_ascii_lowercase() == needle)
                    .unwrap_or(false)
                {
                    return Some(pid);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }

    #[cfg(unix)]
    fn find_command(needle: &str) -> Option<u32> {
        let output = Command::new("/bin/ps")
            .args(["-axo", "pid=,command="])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if line.contains(needle) {
                return line.split_whitespace().next()?.parse().ok();
            }
        }
        None
    }

    #[cfg(unix)]
    fn parent_of(pid: u32) -> Option<u32> {
        let output = Command::new("/bin/ps")
            .args(["-o", "ppid=", "-p", &pid.to_string()])
            .output()
            .ok()?;
        String::from_utf8_lossy(&output.stdout).trim().parse().ok()
    }
}

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::error::{Error, Result};

pub const PREEMPTED: &str = "background model work paused for a foreground job";
pub const STOPPED: &str = "generation stopped";

static ENABLED: AtomicBool = AtomicBool::new(false);
static SHUTDOWN: AtomicBool = AtomicBool::new(false);
static STOPS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static BACKGROUND: Cell<usize> = const { Cell::new(0) };
    static CHAT_STATUS: Cell<bool> = const { Cell::new(false) };
    static CURRENT: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

pub fn enable() {
    SHUTDOWN.store(false, Ordering::SeqCst);
    ENABLED.store(true, Ordering::SeqCst);
    static MONITOR: OnceLock<()> = OnceLock::new();
    MONITOR.get_or_init(|| {
        std::thread::spawn(|| {
            let mut ram = None;
            while !shutting_down() {
                std::thread::sleep(Duration::from_secs(5));
                if crate::resident::held_snapshot().pid == 0 {
                    continue;
                }
                let total = *ram.get_or_insert_with(|| {
                    crate::hardware::detect(&crate::hardware::SystemProbe).ram_bytes
                });
                let pressure = crate::resources::available_memory(total)
                    .is_some_and(|available| available <= crate::resources::desktop_reserve(total));
                // Serialize idle eviction with admission, including long streaming replies.
                if let Ok(state) = global().state.try_lock() {
                    if state.active.is_empty() {
                        crate::resident::maintain_idle(pressure);
                    }
                }
            }
        });
    });
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::SeqCst)
}

pub fn shutting_down() -> bool {
    SHUTDOWN.load(Ordering::SeqCst)
}

pub fn shutdown() {
    SHUTDOWN.store(true, Ordering::SeqCst);
    let state = lock(&global().state);
    for job in &state.active {
        if job.priority == Priority::Background {
            job.preempted.store(true, Ordering::SeqCst);
        }
    }
    global().changed.notify_all();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Foreground,
    Background,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Image,
    Other,
}

#[derive(Debug, Clone)]
pub struct Job {
    pub model: String,
    pub bytes: u64,
    pub kind: Kind,
    pub priority: Priority,
}

impl Job {
    pub fn new(model: &str, bytes: u64, kind: Kind) -> Self {
        Self {
            model: model.to_string(),
            bytes,
            kind,
            priority: if is_background() {
                Priority::Background
            } else {
                Priority::Foreground
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryDecision {
    Ready,
    Wait,
    Insufficient,
}

#[derive(Clone)]
pub struct Active {
    pub id: u64,
    pub model: String,
    pub bytes: u64,
    pub kind: Kind,
    pub priority: Priority,
    pub suspended: bool,
    preempted: Arc<AtomicBool>,
}

struct Waiting {
    id: u64,
    job: Job,
}

#[derive(Default)]
struct State {
    next: u64,
    active: Vec<Active>,
    waiting: Vec<Waiting>,
    foreground: usize,
}

pub struct Scheduler {
    state: Mutex<State>,
    changed: Condvar,
    memory_timeout: Duration,
}

fn global() -> &'static Scheduler {
    static GLOBAL: OnceLock<Scheduler> = OnceLock::new();
    GLOBAL.get_or_init(|| Scheduler::new(Duration::from_secs(5)))
}

type StatusListener = Box<dyn Fn(&str) + Send + Sync>;
static STATUS_LISTENER: OnceLock<StatusListener> = OnceLock::new();

pub fn set_status_listener(listener: impl Fn(&str) + Send + Sync + 'static) {
    let _ = STATUS_LISTENER.set(Box::new(listener));
}

pub fn report_waiting(reason: &str) -> Result<()> {
    if !is_background() && CHAT_STATUS.with(|value| value.get()) {
        if let Some(listener) = STATUS_LISTENER.get() {
            listener(reason);
        }
    }
    Ok(())
}

pub struct ChatStatusScope(bool);

impl ChatStatusScope {
    pub fn enter() -> Self {
        Self(CHAT_STATUS.with(|value| value.replace(true)))
    }
}

impl Drop for ChatStatusScope {
    fn drop(&mut self) {
        CHAT_STATUS.with(|value| value.set(self.0));
    }
}

pub fn is_background() -> bool {
    BACKGROUND.with(|value| value.get() > 0)
}

pub struct BackgroundScope;

impl BackgroundScope {
    pub fn enter() -> Self {
        BACKGROUND.with(|value| value.set(value.get() + 1));
        Self
    }
}

impl Drop for BackgroundScope {
    fn drop(&mut self) {
        BACKGROUND.with(|value| value.set(value.get().saturating_sub(1)));
    }
}

/// Keeps background work from starting between the model steps of one user request.
pub struct ForegroundScope {
    enabled: bool,
}

impl ForegroundScope {
    pub fn enter() -> Self {
        let enabled = enabled() && !is_background();
        if enabled {
            let scheduler = global();
            let mut state = lock(&scheduler.state);
            state.foreground += 1;
            for job in &mut state.active {
                if job.priority == Priority::Background && !job.preempted.load(Ordering::SeqCst) {
                    job.suspended = true;
                    set_suspended(job.id, true);
                }
            }
            scheduler.changed.notify_all();
        }
        Self { enabled }
    }
}

impl Drop for ForegroundScope {
    fn drop(&mut self) {
        if self.enabled {
            let scheduler = global();
            let mut state = lock(&scheduler.state);
            state.foreground -= 1;
            resume_background(&mut state);
            scheduler.changed.notify_all();
        }
    }
}

fn foreground_pending(state: &State) -> bool {
    state.foreground > 0
        || state
            .active
            .iter()
            .any(|job| job.priority == Priority::Foreground)
        || state
            .waiting
            .iter()
            .any(|job| job.job.priority == Priority::Foreground)
}

fn resume_background(state: &mut State) {
    if foreground_pending(state) {
        return;
    }
    for job in &mut state.active {
        if job.suspended {
            job.suspended = false;
            set_suspended(job.id, false);
        }
    }
}

fn next_waiting(state: &State) -> Option<u64> {
    state
        .waiting
        .iter()
        .find(|item| item.job.priority == Priority::Foreground)
        .or_else(|| state.waiting.first())
        .map(|item| item.id)
}

fn preempt(state: &mut State, incoming: &Job) {
    if incoming.priority == Priority::Background {
        return;
    }
    for active in &mut state.active {
        if active.priority != Priority::Background {
            continue;
        }
        // The resident text model serves one request at a time. Interrupt background
        // text work when another text request needs that model, and retry it later.
        if incoming.kind == Kind::Text && active.kind == Kind::Text {
            active.preempted.store(true, Ordering::SeqCst);
            active.suspended = false;
            set_suspended(active.id, false);
        } else if !active.preempted.load(Ordering::SeqCst) {
            active.suspended = true;
            set_suspended(active.id, true);
        }
    }
}

fn compatible(state: &State, job: &Job) -> bool {
    match job.priority {
        Priority::Background => {
            state.active.is_empty()
                && state.foreground == 0
                && !state
                    .waiting
                    .iter()
                    .any(|item| item.job.priority == Priority::Foreground)
        }
        Priority::Foreground => state.active.iter().all(|active| {
            if active.priority == Priority::Background {
                return active.suspended && !active.preempted.load(Ordering::SeqCst);
            }
            match (active.kind, job.kind) {
                (Kind::Text, Kind::Text) => false,
                (Kind::Image, Kind::Image) => false,
                (Kind::Text, Kind::Image | Kind::Other)
                | (Kind::Image | Kind::Other, Kind::Text)
                | (Kind::Image, Kind::Other)
                | (Kind::Other, Kind::Image)
                | (Kind::Other, Kind::Other) => true,
            }
        }),
    }
}

pub struct Permit {
    scheduler: Option<&'static Scheduler>,
    id: u64,
    preempted: Arc<AtomicBool>,
}

impl Permit {
    fn disabled() -> Self {
        Self {
            scheduler: None,
            id: 0,
            preempted: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn preempted(&self) -> bool {
        self.preempted.load(Ordering::SeqCst)
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        if let Some(scheduler) = self.scheduler {
            end_control(self.id);
            let mut state = lock(&scheduler.state);
            state.active.retain(|job| job.id != self.id);
            resume_background(&mut state);
            scheduler.changed.notify_all();
            CURRENT.with(|current| {
                let mut current = current.borrow_mut();
                if let Some(index) = current.iter().rposition(|id| *id == self.id) {
                    current.remove(index);
                }
            });
        }
    }
}

pub fn stop_waiting() {
    STOPS.fetch_add(1, Ordering::SeqCst);
    if enabled() {
        global().changed.notify_all();
    }
}

pub fn stop_token() -> u64 {
    STOPS.load(Ordering::SeqCst)
}

pub fn stopped_since(token: u64) -> bool {
    STOPS.load(Ordering::SeqCst) != token
}

impl Scheduler {
    fn new(memory_timeout: Duration) -> Self {
        Self {
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
            memory_timeout,
        }
    }

    fn acquire(
        &'static self,
        job: Job,
        memory: &mut dyn FnMut(&[Active]) -> Result<MemoryDecision>,
        cancel: &dyn Fn() -> bool,
        waiting: &mut dyn FnMut(&str) -> Result<()>,
    ) -> Result<Permit> {
        let mut state = lock(&self.state);
        if state.waiting.len() >= 8 {
            return Err(Error::msg(
                "The local model queue is full. Wait for a running job to finish.",
            ));
        }
        state.next += 1;
        let id = state.next;
        state.waiting.push(Waiting {
            id,
            job: job.clone(),
        });
        preempt(&mut state, &job);
        let mut shown = String::new();
        let mut memory_since: Option<Instant> = None;
        let mut last_memory_check: Option<Instant> = None;
        let mut last_decision = MemoryDecision::Wait;

        loop {
            if cancel() || (job.priority == Priority::Background && shutting_down()) {
                state.waiting.retain(|item| item.id != id);
                resume_background(&mut state);
                self.changed.notify_all();
                return Err(Error::msg(STOPPED));
            }
            let mut reason = "waiting";
            if next_waiting(&state) == Some(id) && compatible(&state, &job) {
                let due = last_memory_check
                    .map(|last| last.elapsed() >= Duration::from_millis(250))
                    .unwrap_or(true);
                if due {
                    match memory(&state.active) {
                        Ok(decision) => last_decision = decision,
                        Err(err) => {
                            state.waiting.retain(|item| item.id != id);
                            resume_background(&mut state);
                            self.changed.notify_all();
                            return Err(err);
                        }
                    }
                    last_memory_check = Some(Instant::now());
                }
                match last_decision {
                    MemoryDecision::Ready => {
                        state.waiting.retain(|item| item.id != id);
                        let preempted = Arc::new(AtomicBool::new(false));
                        state.active.push(Active {
                            id,
                            model: job.model.clone(),
                            bytes: job.bytes,
                            kind: job.kind,
                            priority: job.priority,
                            suspended: false,
                            preempted: preempted.clone(),
                        });
                        start_control(id, job.priority == Priority::Background, job.kind);
                        CURRENT.with(|current| current.borrow_mut().push(id));
                        self.changed.notify_all();
                        return Ok(Permit {
                            scheduler: Some(self),
                            id,
                            preempted,
                        });
                    }
                    MemoryDecision::Wait | MemoryDecision::Insufficient => {
                        reason = "waiting-memory";
                        // A suspended background model still occupies memory. Stop it so
                        // the foreground job can unload that model and continue.
                        for active in &mut state.active {
                            if job.priority == Priority::Foreground
                                && active.priority == Priority::Background
                                && active.suspended
                            {
                                active.preempted.store(true, Ordering::SeqCst);
                                active.suspended = false;
                                set_suspended(active.id, false);
                            }
                        }
                        if state.active.is_empty() {
                            let since = *memory_since.get_or_insert_with(Instant::now);
                            if since.elapsed() >= self.memory_timeout {
                                state.waiting.retain(|item| item.id != id);
                                resume_background(&mut state);
                                self.changed.notify_all();
                                return Err(Error::msg(format!(
                                    "not enough memory to run this model: it needs about {:.1} GB. Close other applications or choose a smaller model.",
                                    job.bytes as f64 / crate::resources::GIB as f64
                                )));
                            }
                        } else {
                            memory_since = None;
                        }
                    }
                }
            } else {
                // Recheck memory as soon as the running jobs change.
                last_memory_check = None;
            }
            if shown != reason {
                shown = reason.to_string();
                drop(state);
                let result = waiting(reason);
                state = lock(&self.state);
                if let Err(err) = result {
                    state.waiting.retain(|item| item.id != id);
                    resume_background(&mut state);
                    self.changed.notify_all();
                    return Err(err);
                }
                continue;
            }
            state = self
                .changed
                .wait_timeout(state, Duration::from_millis(50))
                .unwrap_or_else(|poison| poison.into_inner())
                .0;
            // A finished job frees memory; check again promptly.
            if state.active.is_empty() && memory_since.is_none() {
                last_memory_check = None;
            }
        }
    }
}

pub fn acquire(
    job: Job,
    memory: &mut dyn FnMut(&[Active]) -> Result<MemoryDecision>,
    cancel: &dyn Fn() -> bool,
    waiting: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<Permit> {
    if !enabled() || CURRENT.with(|current| !current.borrow().is_empty()) {
        return Ok(Permit::disabled());
    }
    global().acquire(job, memory, cancel, waiting)
}

/// The models running now and the memory each was given.
pub fn running_models() -> Vec<(String, u64)> {
    lock(&global().state)
        .active
        .iter()
        .map(|job| (job.model.clone(), job.bytes))
        .collect()
}

pub fn foreground_busy() -> bool {
    enabled() && foreground_pending(&lock(&global().state))
}

/// Whether a text job other than the current one is using the resident model.
pub fn other_text_active() -> bool {
    if !enabled() {
        return false;
    }
    let current = CURRENT.with(|current| current.borrow().clone());
    lock(&global().state)
        .active
        .iter()
        .any(|job| job.kind == Kind::Text && !current.contains(&job.id))
}

pub fn current_preempted() -> bool {
    let Some(id) = CURRENT.with(|current| current.borrow().last().copied()) else {
        return false;
    };
    lock(&global().state)
        .active
        .iter()
        .any(|job| job.id == id && job.preempted.load(Ordering::SeqCst))
}

/// Cancellation for one generation. Background work ignores the user's reply Stop button.
pub struct GenerationCancel {
    pub path: std::path::PathBuf,
    pub background: bool,
    preempted: Arc<AtomicBool>,
}

impl GenerationCancel {
    pub fn new(path: std::path::PathBuf, permit: &Permit) -> Self {
        Self {
            path,
            background: enabled() && is_background(),
            preempted: permit.preempted.clone(),
        }
    }
}

impl crate::runners::CancelCheck for GenerationCancel {
    fn cancelled(&self) -> bool {
        if self.background {
            self.preempted.load(Ordering::SeqCst) || shutting_down()
        } else {
            self.path.exists() || self.preempted.load(Ordering::SeqCst)
        }
    }
}

struct Controlled {
    id: u64,
    pids: Vec<u32>,
    background: bool,
    text: bool,
    pacing: bool,
    suspended: bool,
    stopped: bool,
    changed: Instant,
}

#[derive(Default)]
struct Control {
    jobs: Vec<Controlled>,
}

fn control() -> &'static (Mutex<Control>, Condvar) {
    static CONTROL: OnceLock<(Mutex<Control>, Condvar)> = OnceLock::new();
    CONTROL.get_or_init(|| (Mutex::new(Control::default()), Condvar::new()))
}

#[cfg(unix)]
fn signal(pid: u32, stop: bool) {
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    #[cfg(target_os = "macos")]
    let (stop_signal, continue_signal) = (17, 19);
    #[cfg(not(target_os = "macos"))]
    let (stop_signal, continue_signal) = (19, 18);
    if pid > 0 {
        // The signal goes only to the model process recorded for this job.
        unsafe {
            kill(pid as i32, if stop { stop_signal } else { continue_signal });
        }
    }
}

#[cfg(not(unix))]
fn signal(_pid: u32, _stop: bool) {}

impl Controlled {
    fn set_stopped(&mut self, stopped: bool) {
        if self.stopped != stopped {
            for pid in &self.pids {
                signal(*pid, stopped);
            }
            self.stopped = stopped;
        }
        self.changed = Instant::now();
    }
}

fn start_control(id: u64, background: bool, kind: Kind) {
    let (mutex, changed) = control();
    lock(mutex).jobs.push(Controlled {
        id,
        pids: Vec::new(),
        background,
        text: kind == Kind::Text,
        pacing: false,
        suspended: false,
        stopped: false,
        changed: Instant::now(),
    });
    changed.notify_all();
}

fn end_control(id: u64) {
    let mut control = lock(&control().0);
    if let Some(index) = control.jobs.iter().position(|job| job.id == id) {
        let mut job = control.jobs.remove(index);
        job.set_stopped(false);
    }
}

fn set_suspended(id: u64, suspended: bool) {
    let mut control = lock(&control().0);
    if let Some(job) = control.jobs.iter_mut().find(|job| job.id == id) {
        job.suspended = suspended;
        job.set_stopped(suspended);
    }
}

/// Associates a model process with the job running on this thread.
pub fn attach_process(pid: u32) {
    if !enabled() {
        return;
    }
    let Some(id) = CURRENT.with(|current| current.borrow().last().copied()) else {
        return;
    };
    let mut control = lock(&control().0);
    if let Some(job) = control.jobs.iter_mut().find(|job| job.id == id) {
        if !job.pids.contains(&pid) {
            job.pids.push(pid);
            if job.stopped {
                signal(pid, true);
            }
        }
    }
}

pub fn active_memory(id: u64) -> u64 {
    let pids = lock(&control().0)
        .jobs
        .iter()
        .find(|job| job.id == id)
        .map(|job| job.pids.clone())
        .unwrap_or_default();
    pids.into_iter()
        .map(|pid| {
            std::process::Command::new("/bin/ps")
                .args(["-o", "rss=", "-p", &pid.to_string()])
                .output()
                .ok()
                .and_then(|output| {
                    String::from_utf8_lossy(&output.stdout)
                        .trim()
                        .parse::<u64>()
                        .ok()
                })
                .unwrap_or(0)
                .saturating_mul(1024)
        })
        .sum()
}

/// Removes a process before it exits so pacing cannot signal a reused process id.
pub fn detach_process(pid: u32) {
    if !enabled() {
        return;
    }
    let mut control = lock(&control().0);
    for job in &mut control.jobs {
        if job.pids.contains(&pid) {
            if job.stopped {
                signal(pid, false);
            }
            job.pids.retain(|item| *item != pid);
        }
    }
}

/// Starts short pauses after the text model has loaded.
pub fn start_pacing() {
    if !enabled() {
        return;
    }
    let Some(id) = CURRENT.with(|current| current.borrow().last().copied()) else {
        return;
    };
    {
        let mut control = lock(&control().0);
        if let Some(job) = control.jobs.iter_mut().find(|job| job.id == id) {
            if job.text {
                job.pacing = true;
                job.changed = Instant::now();
            }
        }
    }
    start_pacer();
    control().1.notify_all();
}

fn intervals(background: bool) -> (Duration, Duration) {
    if background {
        (Duration::from_millis(20), Duration::from_millis(12))
    } else {
        (Duration::from_millis(24), Duration::from_millis(8))
    }
}

fn pace(control: &mut Control, now: Instant) -> bool {
    let mut any = false;
    for job in &mut control.jobs {
        if !job.pacing || job.suspended {
            continue;
        }
        any = true;
        let (run, pause) = intervals(job.background);
        let elapsed = now.saturating_duration_since(job.changed);
        if job.stopped {
            if elapsed >= pause {
                job.set_stopped(false);
            }
        } else if elapsed >= run && !job.pids.is_empty() {
            job.set_stopped(true);
        }
    }
    any
}

fn start_pacer() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        std::thread::spawn(|| {
            let (mutex, changed) = control();
            let mut state = lock(mutex);
            loop {
                if pace(&mut state, Instant::now()) {
                    state = changed
                        .wait_timeout(state, Duration::from_millis(2))
                        .unwrap_or_else(|poison| poison.into_inner())
                        .0;
                } else {
                    state = changed
                        .wait(state)
                        .unwrap_or_else(|poison| poison.into_inner());
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn scheduler() -> &'static Scheduler {
        Box::leak(Box::new(Scheduler::new(Duration::from_millis(100))))
    }

    fn job(kind: Kind, priority: Priority) -> Job {
        Job {
            model: "model".into(),
            bytes: 1,
            kind,
            priority,
        }
    }

    fn take(s: &'static Scheduler, job: Job) -> Permit {
        s.acquire(
            job,
            &mut |_| Ok(MemoryDecision::Ready),
            &|| false,
            &mut |_| Ok(()),
        )
        .unwrap()
    }

    fn wait_for(s: &Scheduler, count: usize) {
        let start = Instant::now();
        while lock(&s.state).waiting.len() < count {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn rejects_overflow_before_starting_another_model() {
        let s = scheduler();
        for id in 1..=8 {
            lock(&s.state).waiting.push(Waiting {
                id,
                job: job(Kind::Other, Priority::Foreground),
            });
        }
        let result = s.acquire(
            job(Kind::Text, Priority::Foreground),
            &mut |_| panic!("unexpected admission"),
            &|| false,
            &mut |_| Ok(()),
        );
        assert!(result.err().unwrap().to_string().contains("queue is full"));
        assert_eq!(lock(&s.state).waiting.len(), 8);
    }

    #[test]
    fn foreground_jobs_run_before_waiting_background_jobs() {
        let s = scheduler();
        let first = take(s, job(Kind::Text, Priority::Foreground));
        let (tx, rx) = mpsc::channel();
        let bg_tx = tx.clone();
        let bg = std::thread::spawn(move || {
            let _permit = take(s, job(Kind::Text, Priority::Background));
            bg_tx.send("background").unwrap();
        });
        wait_for(s, 1);
        let fg = std::thread::spawn(move || {
            let mut shown = Vec::new();
            let _permit = s
                .acquire(
                    job(Kind::Text, Priority::Foreground),
                    &mut |_| Ok(MemoryDecision::Ready),
                    &|| false,
                    &mut |reason| {
                        shown.push(reason.to_string());
                        Ok(())
                    },
                )
                .unwrap();
            tx.send("foreground").unwrap();
            shown
        });
        wait_for(s, 2);
        drop(first);
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            "foreground"
        );
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            "background"
        );
        assert_eq!(fg.join().unwrap(), vec!["waiting"]);
        bg.join().unwrap();
    }

    #[test]
    fn memory_limits_concurrency_and_waiting_can_be_stopped() {
        let s = scheduler();
        let text = take(s, job(Kind::Text, Priority::Foreground));
        let image = take(s, job(Kind::Image, Priority::Foreground));
        drop(image);

        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let (tx, rx) = mpsc::channel();
        let waiter = std::thread::spawn(move || {
            s.acquire(
                job(Kind::Image, Priority::Foreground),
                &mut |active| {
                    Ok(if active.is_empty() {
                        MemoryDecision::Ready
                    } else {
                        MemoryDecision::Wait
                    })
                },
                &|| thread_stop.load(Ordering::SeqCst),
                &mut |reason| {
                    let _ = tx.send(reason.to_string());
                    Ok(())
                },
            )
            .err()
            .map(|err| err.to_string())
        });
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            "waiting-memory"
        );
        stop.store(true, Ordering::SeqCst);
        assert_eq!(waiter.join().unwrap().as_deref(), Some(STOPPED));
        drop(text);

        let error = s
            .acquire(
                job(Kind::Text, Priority::Foreground),
                &mut |_| Ok(MemoryDecision::Insufficient),
                &|| false,
                &mut |_| Ok(()),
            )
            .err()
            .unwrap();
        assert!(error.to_string().contains("not enough memory"));

        let error = s
            .acquire(
                job(Kind::Text, Priority::Foreground),
                &mut |_| Err(Error::msg("memory check failed")),
                &|| false,
                &mut |_| Ok(()),
            )
            .err()
            .unwrap();
        assert_eq!(error.to_string(), "memory check failed");

        let held = take(s, job(Kind::Text, Priority::Foreground));
        let error = s
            .acquire(
                job(Kind::Text, Priority::Foreground),
                &mut |_| Ok(MemoryDecision::Ready),
                &|| false,
                &mut |_| Err(Error::msg("status failed")),
            )
            .err()
            .unwrap();
        assert_eq!(error.to_string(), "status failed");
        drop(held);
    }

    #[test]
    fn foreground_work_interrupts_or_suspends_background_work() {
        let s = scheduler();
        let background = take(s, job(Kind::Text, Priority::Background));
        let image = take(s, job(Kind::Image, Priority::Foreground));
        assert!(lock(&s.state).active[0].suspended);
        drop(image);
        assert!(!lock(&s.state).active[0].suspended);

        let waiter = std::thread::spawn(move || {
            let _text = take(s, job(Kind::Text, Priority::Foreground));
        });
        let start = Instant::now();
        while !background.preempted() {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(2));
        }
        drop(background);
        waiter.join().unwrap();
    }

    #[test]
    fn pacing_alternates_work_and_short_pauses() {
        let start = Instant::now();
        let mut control = Control {
            jobs: vec![Controlled {
                id: 1,
                pids: vec![0],
                background: false,
                text: true,
                pacing: true,
                suspended: false,
                stopped: false,
                changed: start,
            }],
        };
        assert!(pace(&mut control, start + Duration::from_millis(30)));
        assert!(control.jobs[0].stopped);
        control.jobs[0].changed = start;
        pace(&mut control, start + Duration::from_millis(10));
        assert!(!control.jobs[0].stopped);
        control.jobs[0].suspended = true;
        assert!(!pace(&mut control, start + Duration::from_secs(1)));
        assert!(intervals(true).1 > intervals(false).1);
    }
}

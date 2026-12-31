use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, LazyLock, Mutex, MutexGuard};
use std::thread::{self, ThreadId};

use crate::paths::AppPaths;

#[derive(Default)]
struct Queue {
    next: u64,
    serving: u64,
    owner: Option<ThreadId>,
}

static QUEUES: LazyLock<Mutex<HashMap<PathBuf, Queue>>> = LazyLock::new(Mutex::default);
static CHANGED: Condvar = Condvar::new();

fn lock() -> MutexGuard<'static, HashMap<PathBuf, Queue>> {
    QUEUES.lock().unwrap_or_else(|error| error.into_inner())
}

pub(crate) struct Turn<'a>(&'a Path);

impl<'a> Turn<'a> {
    /// Hold a turn for the complete request, including updates to a chat or gallery.
    pub(crate) fn enter(paths: &'a AppPaths) -> Option<Self> {
        let home = &paths.home;
        let thread = thread::current().id();
        let mut queues = lock();
        let queue = queues.entry(home.clone()).or_default();
        // A helper reply can generate an image through one of its tools.
        if queue.owner == Some(thread) {
            return None;
        }
        let ticket = queue.next;
        queue.next += 1;
        loop {
            let queue = queues.get_mut(home).expect("a queued turn keeps its entry");
            if queue.serving == ticket {
                queue.owner = Some(thread);
                return Some(Self(home));
            }
            queues = CHANGED
                .wait(queues)
                .unwrap_or_else(|error| error.into_inner());
        }
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut queues = lock();
        let queue = queues
            .get_mut(self.0)
            .expect("an active turn keeps its entry");
        queue.owner = None;
        queue.serving += 1;
        if queue.serving == queue.next {
            queues.remove(self.0);
        }
        CHANGED.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    #[test]
    fn gives_each_home_ordered_turns_and_allows_nested_work() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let held = Turn::enter(&paths).unwrap();
        assert!(Turn::enter(&paths).is_none());
        let other = AppPaths::from_home(dir.path().join("other"));
        assert!(Turn::enter(&other).is_some());

        let (started, observed) = mpsc::channel();
        thread::scope(|scope| {
            for id in 1..=2 {
                let started = started.clone();
                let paths = &paths;
                scope.spawn(move || {
                    let _turn = Turn::enter(paths);
                    started.send(id).unwrap();
                });
                let deadline = Instant::now() + Duration::from_secs(5);
                while lock()[&paths.home].next <= id {
                    if Instant::now() >= deadline {
                        drop(held);
                        panic!("request did not join the queue");
                    }
                    thread::yield_now();
                }
            }
            assert!(observed.try_recv().is_err());
            drop(held);
            assert_eq!(observed.recv_timeout(Duration::from_secs(5)).unwrap(), 1);
            assert_eq!(observed.recv_timeout(Duration::from_secs(5)).unwrap(), 2);
        });
        assert!(!lock().contains_key(&paths.home));
    }
}

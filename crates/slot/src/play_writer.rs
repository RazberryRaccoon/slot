//! Writes `Saves/play_log.txt` away from the thread that draws. A card write can take a third of
//! a second, and the count is saved once a minute while you play.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use slot_store::PlayLog;

#[derive(Default)]
struct Queue {
    next: Option<(PathBuf, PlayLog)>,
    busy: bool,
    closed: bool,
}

type Shared = Arc<(Mutex<Queue>, Condvar)>;

pub struct PlayWriter {
    shared: Shared,
    threaded: bool,
}

impl PlayWriter {
    pub fn spawn() -> Self {
        let shared: Shared = Arc::default();
        let worker = shared.clone();
        let threaded = thread::Builder::new()
            .name("slot-play-log".into())
            .spawn(move || work(&worker))
            .is_ok();
        PlayWriter { shared, threaded }
    }

    /// Queue the log. Only the newest waits: each one holds everything the last one did.
    pub fn save(&self, root: &Path, log: &PlayLog) {
        if !self.threaded || slot_store::write_at_once() {
            return write(root, log);
        }
        let (lock, wake) = &*self.shared;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        q.next = Some((root.to_path_buf(), log.clone()));
        wake.notify_all();
    }

    /// Wait until everything queued is on the card.
    pub fn flush(&self) {
        let (lock, wake) = &*self.shared;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        while q.next.is_some() || q.busy {
            q = wake.wait(q).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl Drop for PlayWriter {
    fn drop(&mut self) {
        self.flush();
        let (lock, wake) = &*self.shared;
        lock.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
        wake.notify_all();
    }
}

fn work(shared: &Shared) {
    let (lock, wake) = &**shared;
    loop {
        let (root, log) = {
            let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(job) = q.next.take() {
                    q.busy = true;
                    break job;
                }
                if q.closed {
                    return;
                }
                q = wake.wait(q).unwrap_or_else(|e| e.into_inner());
            }
        };
        write(&root, &log);
        lock.lock().unwrap_or_else(|e| e.into_inner()).busy = false;
        wake.notify_all();
    }
}

fn write(root: &Path, log: &PlayLog) {
    if let Err(e) = slot_store::write_play_log(root, log) {
        eprintln!("slot: play log: {e}");
    }
}

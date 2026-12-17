//! Menu music: songs from the card, decoded a second ahead on a thread of their own and laid
//! under whatever else the output plays. Faded out, it holds its place and costs nothing.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use slot_store::{song_path, songs, MusicPick};

use super::song::Song;

/// How long a full fade takes.
const FADE_S: f32 = 0.6;
const CHUNK: usize = 2048;

#[derive(Default)]
struct Queue {
    samples: VecDeque<i16>,
    /// Goes up with each new choice, so a late chunk of the old song is thrown away.
    choice: u64,
    gain: f32,
}

/// The samples waiting to be heard, and how loud they should be.
#[derive(Default)]
pub struct Bed {
    queue: Mutex<Queue>,
    room: Condvar,
    /// The loudness being faded to, as f32 bits. 0 = hold the song where it is.
    target: AtomicU32,
}

impl Bed {
    pub fn set_gain(&self, gain: f32) {
        self.target
            .store(gain.max(0.0).to_bits(), Ordering::Relaxed);
    }

    fn target(&self) -> f32 {
        f32::from_bits(self.target.load(Ordering::Relaxed))
    }

    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Add the music to `out` (stereo at `rate`), moving the loudness towards its target.
    pub fn mix_into(&self, out: &mut [i16], rate: u32) {
        let target = self.target();
        let mut q = self.lock();
        if (target == 0.0 && q.gain == 0.0) || q.samples.is_empty() {
            if target == 0.0 {
                q.gain = 0.0;
            }
            return;
        }
        let step = 1.0 / (FADE_S * rate.max(1) as f32);
        for frame in out.chunks_exact_mut(2) {
            let toward = target - q.gain;
            q.gain += toward.clamp(-step, step);
            if q.gain == 0.0 {
                break;
            }
            let gain = q.gain;
            for s in frame {
                let m = q.samples.pop_front().unwrap_or(0) as f32 * gain;
                *s = s.saturating_add(m as i16);
            }
        }
        drop(q);
        self.room.notify_all();
    }

    fn change(&self) -> u64 {
        let mut q = self.lock();
        q.samples.clear();
        q.gain = 0.0;
        q.choice += 1;
        self.room.notify_all();
        q.choice
    }
}

/// Plays the chosen song, or all of them shuffled, into a `Bed`.
pub struct MenuMusic {
    root: PathBuf,
    bed: Arc<Bed>,
    playing: Option<(MusicPick, u32, Worker)>,
}

struct Worker {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl MenuMusic {
    pub fn new(root: PathBuf, bed: Arc<Bed>) -> Self {
        MenuMusic {
            root,
            bed,
            playing: None,
        }
    }

    /// Called every frame: `gain` is how loud the music should be right now, 0 for not at all.
    pub fn sync(&mut self, pick: &MusicPick, rate: u32, gain: f32) {
        let gain = match pick {
            MusicPick::Off => 0.0,
            _ => gain,
        };
        let starting = gain > 0.0 && self.bed.target() == 0.0;
        self.bed.set_gain(gain);
        let stale = self
            .playing
            .as_ref()
            .is_some_and(|(p, r, w)| p != pick || *r != rate || (starting && w.finished()));
        if stale {
            self.stop();
        }
        if gain > 0.0 && rate > 0 && self.playing.is_none() {
            let worker = Worker::start(self.root.clone(), pick.clone(), rate, self.bed.clone());
            self.playing = Some((pick.clone(), rate, worker));
        }
    }

    /// Songs may have come or gone (the card was shared over Wi-Fi, say): look again.
    pub fn stop(&mut self) {
        if let Some((_, _, worker)) = self.playing.take() {
            worker.stop.store(true, Ordering::Relaxed);
            // not waited for: it may be halfway through opening a song, and it can no longer
            // add to the queue
            self.bed.change();
        }
    }
}

impl Drop for MenuMusic {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Worker {
    /// It found nothing to play. Songs may have been added since.
    fn finished(&self) -> bool {
        self.join.as_ref().is_none_or(JoinHandle::is_finished)
    }

    fn start(root: PathBuf, pick: MusicPick, rate: u32, bed: Arc<Bed>) -> Worker {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let choice = bed.change();
        let join = std::thread::Builder::new()
            .name("slot-music".into())
            .spawn(move || play(&root, &pick, rate, &bed, choice, &flag))
            .map_err(|e| eprintln!("slot: music: no thread: {e}"))
            .ok();
        Worker { stop, join }
    }
}

fn play(
    root: &std::path::Path,
    pick: &MusicPick,
    rate: u32,
    bed: &Bed,
    choice: u64,
    stop: &AtomicBool,
) {
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    let mut last: Option<String> = None;
    while !stop.load(Ordering::Relaxed) {
        let all = songs(root);
        let order = match pick {
            MusicPick::Song(name) if all.contains(name) => vec![name.clone()],
            _ => shuffled(all, last.as_deref(), &mut seed),
        };
        let mut heard = false;
        for name in order {
            let mut song = match Song::open(&song_path(root, &name), rate) {
                Ok(song) => song,
                Err(e) => {
                    eprintln!("slot: music: {name}: {e}");
                    continue;
                }
            };
            eprintln!("slot: music: playing {name}");
            let mut chunk = vec![0i16; CHUNK * 2];
            while !song.ended() {
                let made = song.fill(&mut chunk);
                if made == 0 {
                    break;
                }
                heard = true;
                if !hand_over(bed, &chunk[..made * 2], rate, choice, stop) {
                    return;
                }
            }
            last = Some(name);
        }
        if !heard {
            // an empty folder, or nothing in it that plays
            return;
        }
    }
}

/// Put `samples` on the queue once there's room. False = this song is no longer wanted.
fn hand_over(bed: &Bed, samples: &[i16], rate: u32, choice: u64, stop: &AtomicBool) -> bool {
    let full = rate as usize * 2;
    let mut q = bed.lock();
    loop {
        if stop.load(Ordering::Relaxed) || q.choice != choice {
            return false;
        }
        if q.samples.len() < full {
            q.samples.extend(samples);
            return true;
        }
        q = bed
            .room
            .wait_timeout(q, Duration::from_secs(5))
            .map(|(q, _)| q)
            .unwrap_or_else(|e| e.into_inner().0);
    }
}

/// Every song once, in a new order that doesn't start with the one just heard.
fn shuffled(mut names: Vec<String>, last: Option<&str>, seed: &mut u64) -> Vec<String> {
    for i in (1..names.len()).rev() {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        names.swap(i, (*seed % (i as u64 + 1)) as usize);
    }
    if names.len() > 1 && names.first().map(String::as_str) == last {
        names.rotate_left(1);
    }
    names
}

#[cfg(test)]
mod tests {
    use super::super::song::tests::wav;
    use super::*;

    fn until(mut done: impl FnMut() -> bool) -> bool {
        for _ in 0..400 {
            if done() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    fn card(names: &[&str]) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("Music")).unwrap();
        for n in names {
            wav(&d.path().join("Music").join(n), 44_100, 2, 0.5);
        }
        d
    }

    #[test]
    fn music_fades_in_over_other_sound_and_holds_its_place_when_faded_out() {
        let d = card(&["a.wav"]);
        let bed = Arc::new(Bed::default());
        let mut m = MenuMusic::new(d.path().into(), bed.clone());
        m.sync(&MusicPick::Shuffle, 48_000, 0.5);
        assert!(until(|| bed.lock().samples.len() >= 48_000 * 2));
        let mut out = vec![100i16; 48_000 * 2];
        bed.mix_into(&mut out, 48_000);
        assert!(
            out[..200].iter().all(|v| (v - 100).abs() < 50),
            "it fades in"
        );
        let top = out.iter().map(|v| v.abs()).max().unwrap();
        assert!(top > 4_000, "then it's heard: {top}");
        m.sync(&MusicPick::Shuffle, 48_000, 0.0);
        let mut out = vec![0i16; 48_000 * 2];
        assert!(until(|| bed.lock().samples.len() >= 48_000 * 2));
        bed.mix_into(&mut out, 48_000);
        assert!(out[60_000..].iter().all(|v| *v == 0), "it fades out");
        let held = bed.lock().samples.len();
        bed.mix_into(&mut out, 48_000);
        assert_eq!(bed.lock().samples.len(), held, "and waits");
    }

    #[test]
    fn a_missing_song_shuffles_and_an_empty_or_broken_folder_just_stays_quiet() {
        let d = card(&["a.wav"]);
        let bed = Arc::new(Bed::default());
        let mut m = MenuMusic::new(d.path().into(), bed.clone());
        m.sync(&MusicPick::Song("gone.mp3".into()), 48_000, 1.0);
        assert!(until(|| !bed.lock().samples.is_empty()));
        m.stop();
        assert!(bed.lock().samples.is_empty());
        std::fs::write(d.path().join("Music/a.wav"), b"not a song").unwrap();
        m.sync(&MusicPick::Shuffle, 48_000, 1.0);
        let done = |m: &MenuMusic| m.playing.as_ref().unwrap().2.finished();
        assert!(until(|| done(&m)), "a broken folder must not spin");
        assert!(bed.lock().samples.is_empty());
    }

    #[test]
    fn a_shuffle_plays_every_song_and_never_the_same_one_twice_running() {
        let names: Vec<String> = ["a", "b", "c", "d"].map(String::from).into();
        let mut seed = 7;
        let mut last: Option<String> = None;
        for _ in 0..200 {
            let order = shuffled(names.clone(), last.as_deref(), &mut seed);
            assert_ne!(order.first(), last.as_ref());
            let mut sorted = order.clone();
            sorted.sort();
            assert_eq!(sorted, names);
            last = order.last().cloned();
        }
    }
}

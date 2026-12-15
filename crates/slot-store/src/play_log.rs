//! How long each game has been played on this card: `Saves/play_log.txt`.
//!
//! One line per game (`<TAB>` = a tab), `<system>/<stem>` then tab-separated `key=value` fields, so a later
//! version can add fields and an older one keeps what it doesn't know:
//!
//! ```text
//! GBA/Golden Sun<TAB>seconds=45600<TAB>elsewhere=7200<TAB>first=1765500000<TAB>last=1765590000<TAB>sessions=12<TAB>months=2026-11:3600,2026-12:42000
//! ```
//!
//! - `seconds`: play this card measured (paused, menu and sleep time not counted).
//! - `elsewhere`: time played before, on another device, typed in by hand. Kept apart so the
//!   measured time stays honest; the total shown is both.
//! - `first`, `last`: Unix seconds of the first and latest play.
//! - `sessions`: times the cart was inserted and played.
//! - `months`: measured play per calendar month ("2026-12"), by the card's local clock.
//! - `milestones`: RetroAchievements story milestones reached on this card, each with the play
//!   time (seconds) it took to get there: `milestones=12345:3600,12346:9000`. It tells the
//!   time-left estimate your own pace.
//!
//! The idea of a plain per-game play file comes from slotPlus (github.com/nelynes/slotPlus).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use crate::{atomic_write, Platform};

pub const PLAY_LOG_FILE: &str = "play_log.txt";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayRecord {
    pub seconds: u64,
    pub elsewhere: u64,
    pub first: Option<u64>,
    pub last: Option<u64>,
    pub sessions: u32,
    pub months: BTreeMap<String, u64>,
    /// Story milestone (achievement id) -> total play seconds when it was reached.
    pub milestones: BTreeMap<u32, u64>,
    other: Vec<(String, String)>,
}

impl PlayRecord {
    /// Measured play plus any typed in from elsewhere.
    pub fn total(&self) -> u64 {
        self.seconds + self.elsewhere
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayLog {
    games: HashMap<String, PlayRecord>,
}

pub fn play_log_path(root: &Path) -> PathBuf {
    root.join("Saves").join(PLAY_LOG_FILE)
}

fn key(platform: Platform, stem: &str) -> String {
    format!("{}/{stem}", platform.hardware().dir_name())
}

/// "2026-12", the month a local time (seconds, in the card's zone) falls in.
pub fn month_key(local: i64) -> String {
    let (y, m, _) = crate::civil_from_days(local.div_euclid(86_400));
    format!("{y:04}-{m:02}")
}

impl PlayLog {
    pub fn get(&self, platform: Platform, stem: &str) -> Option<&PlayRecord> {
        self.games.get(&key(platform, stem))
    }

    pub fn record(&self, platform: Platform, stem: &str) -> PlayRecord {
        self.get(platform, stem).cloned().unwrap_or_default()
    }

    fn entry(&mut self, platform: Platform, stem: &str) -> &mut PlayRecord {
        self.games.entry(key(platform, stem)).or_default()
    }

    /// A stretch of play that ended at `now` (Unix seconds); `month` when the clock is set.
    pub fn add_play(
        &mut self,
        platform: Platform,
        stem: &str,
        seconds: u64,
        now: u64,
        month: Option<&str>,
    ) {
        if seconds == 0 {
            return;
        }
        let r = self.entry(platform, stem);
        r.seconds += seconds;
        r.last = Some(now);
        r.first.get_or_insert(now.saturating_sub(seconds));
        if let Some(m) = month {
            *r.months.entry(m.to_string()).or_default() += seconds;
        }
    }

    /// A story milestone was reached after `played` seconds of play in all. The first time is kept.
    pub fn mark_milestone(&mut self, platform: Platform, stem: &str, id: u32, played: u64) {
        self.entry(platform, stem)
            .milestones
            .entry(id)
            .or_insert(played);
    }

    /// The cart went in and the game started.
    pub fn add_session(&mut self, platform: Platform, stem: &str) {
        self.entry(platform, stem).sessions += 1;
    }

    /// Time played before, elsewhere, as typed in. Replaces what was typed before.
    pub fn set_elsewhere(&mut self, platform: Platform, stem: &str, seconds: u64) {
        self.entry(platform, stem).elsewhere = seconds;
    }

    /// A game was renamed on the card: its record follows it.
    pub fn rename(&mut self, platform: Platform, from: &str, to: &str) {
        if let Some(r) = self.games.remove(&key(platform, from)) {
            self.games.insert(key(platform, to), r);
        }
    }

    pub fn parse(text: &str) -> PlayLog {
        let mut games = HashMap::new();
        for line in text.lines() {
            if line.starts_with('#') {
                continue;
            }
            let mut fields = line.split('\t');
            let Some(name) = fields.next().filter(|n| n.contains('/')) else {
                continue;
            };
            let mut r = PlayRecord::default();
            for field in fields {
                let Some((k, v)) = field.split_once('=') else {
                    continue;
                };
                let n = v.parse::<u64>().ok();
                match (k, n) {
                    ("seconds", Some(n)) => r.seconds = n,
                    ("elsewhere", Some(n)) => r.elsewhere = n,
                    ("first", Some(n)) => r.first = Some(n),
                    ("last", Some(n)) => r.last = Some(n),
                    ("sessions", Some(n)) => r.sessions = n.min(u64::from(u32::MAX)) as u32,
                    ("months", _) => {
                        for part in v.split(',') {
                            if let Some((m, n)) = part.split_once(':') {
                                if let Ok(n) = n.parse::<u64>() {
                                    r.months.insert(m.to_string(), n);
                                }
                            }
                        }
                    }
                    ("milestones", _) => {
                        for part in v.split(',') {
                            if let Some((id, n)) = part.split_once(':') {
                                if let (Ok(id), Ok(n)) = (id.parse::<u32>(), n.parse::<u64>()) {
                                    r.milestones.insert(id, n);
                                }
                            }
                        }
                    }
                    _ => r.other.push((k.to_string(), v.to_string())),
                }
            }
            games.insert(name.to_string(), r);
        }
        PlayLog { games }
    }

    pub fn text(&self) -> String {
        let mut names: Vec<&String> = self.games.keys().collect();
        names.sort();
        let mut out = String::from("# slot play log: <system>/<game>, then key=value fields\n");
        for name in names {
            let r = &self.games[name];
            out.push_str(name);
            out.push_str(&format!("\tseconds={}", r.seconds));
            if r.elsewhere > 0 {
                out.push_str(&format!("\telsewhere={}", r.elsewhere));
            }
            for (k, v) in [("first", r.first), ("last", r.last)] {
                if let Some(v) = v {
                    out.push_str(&format!("\t{k}={v}"));
                }
            }
            if r.sessions > 0 {
                out.push_str(&format!("\tsessions={}", r.sessions));
            }
            if !r.months.is_empty() {
                let months: Vec<String> =
                    r.months.iter().map(|(m, n)| format!("{m}:{n}")).collect();
                out.push_str(&format!("\tmonths={}", months.join(",")));
            }
            if !r.milestones.is_empty() {
                let m: Vec<String> = r
                    .milestones
                    .iter()
                    .map(|(id, n)| format!("{id}:{n}"))
                    .collect();
                out.push_str(&format!("\tmilestones={}", m.join(",")));
            }
            for (k, v) in &r.other {
                out.push_str(&format!("\t{k}={v}"));
            }
            out.push('\n');
        }
        out
    }
}

/// The card's play log; empty when there is none yet or it can't be read.
pub fn read_play_log(root: &Path) -> PlayLog {
    std::fs::read_to_string(play_log_path(root))
        .map(|t| PlayLog::parse(&t))
        .unwrap_or_default()
}

pub fn write_play_log(root: &Path, log: &PlayLog) -> std::io::Result<()> {
    let path = play_log_path(root);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    atomic_write(&path, log.text().as_bytes())
}

/// "12h 05m", "45m", or "under a minute".
pub fn play_time_text(seconds: u64) -> String {
    let minutes = seconds / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) => "under a minute".to_string(),
        (0, m) => format!("{m}m"),
        (h, m) => format!("{h}h {m:02}m"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_adds_up_and_survives_a_round_trip() {
        let mut log = PlayLog::default();
        log.add_session(Platform::Gba, "Golden Sun");
        log.add_play(Platform::Gba, "Golden Sun", 600, 10_000, Some("2026-12"));
        log.add_play(Platform::Gba, "Golden Sun", 60, 20_000, Some("2026-12"));
        log.set_elsewhere(Platform::Gba, "Golden Sun", 3600);
        let back = PlayLog::parse(&log.text());
        let r = back.record(Platform::Gba, "Golden Sun");
        assert_eq!(r.seconds, 660);
        assert_eq!(r.total(), 4260);
        assert_eq!(r.first, Some(9_400));
        assert_eq!(r.last, Some(20_000));
        assert_eq!(r.sessions, 1);
        assert_eq!(r.months.get("2026-12"), Some(&660));
        assert_eq!(back, log);
    }

    #[test]
    fn gbav_and_gba_share_a_system_folder_name() {
        let mut log = PlayLog::default();
        log.add_play(Platform::Gbav, "Shrek", 5, 1, None);
        assert!(log.text().contains("GBA/Shrek\tseconds=5"));
        assert_eq!(log.record(Platform::Gba, "Shrek").seconds, 5);
    }

    #[test]
    fn fields_it_does_not_know_are_kept() {
        let text = "GB/Tetris\tseconds=5\tshine=3\n";
        let log = PlayLog::parse(text);
        assert!(log.text().contains("\tshine=3"));
    }

    #[test]
    fn nothing_played_writes_nothing() {
        let mut log = PlayLog::default();
        log.add_play(Platform::Gb, "Tetris", 0, 1, None);
        assert!(log.get(Platform::Gb, "Tetris").is_none());
    }

    #[test]
    fn play_time_reads_naturally() {
        assert_eq!(play_time_text(20), "under a minute");
        assert_eq!(play_time_text(45 * 60), "45m");
        assert_eq!(play_time_text(12 * 3600 + 5 * 60), "12h 05m");
    }

    #[test]
    fn a_month_is_named_by_its_local_date() {
        // 2026-12-12 00:00 UTC
        assert_eq!(month_key(1_797_033_600), "2026-12");
    }
}

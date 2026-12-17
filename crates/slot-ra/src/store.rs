//! What RetroAchievements keeps on the card, in `Saves/RetroAchievements/`:
//! - `account.txt`: `username<TAB>token` (the login token, never the password).
//! - `cache/`: the server's last word on each game (achievement sets by ROM hash, your unlocks
//!   by game id) so games load and the receipt counts milestones with no network.
//! - `unlocks.txt`: every unlock earned here, written the moment it happens, with whether the
//!   server has it yet: `game<TAB>achievement<TAB>unix time<TAB>rom hash<TAB>0|1`.
use std::collections::{BTreeSet, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const DIR: &str = "Saves/RetroAchievements";

#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalUnlock {
    pub game: u32,
    pub achievement: u32,
    pub when: i64,
    pub hash: String,
    pub synced: bool,
}

impl LocalUnlock {
    fn line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\n",
            self.game,
            self.achievement,
            self.when,
            self.hash,
            u8::from(self.synced)
        )
    }

    fn parse(line: &str) -> Option<LocalUnlock> {
        let mut f = line.split('\t');
        Some(LocalUnlock {
            game: f.next()?.parse().ok()?,
            achievement: f.next()?.parse().ok()?,
            when: f.next()?.parse().ok()?,
            hash: f.next()?.to_string(),
            synced: f.next()? == "1",
        })
    }
}

impl Store {
    /// The store under a card's root.
    pub fn on_card(root: &Path) -> Store {
        Store {
            dir: root.join(DIR),
        }
    }

    pub fn at(dir: PathBuf) -> Store {
        Store { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("tmp");
        {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(bytes)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, path)
    }

    pub fn account(&self) -> Option<(String, String)> {
        let text = std::fs::read_to_string(self.dir.join("account.txt")).ok()?;
        let (user, token) = text.trim().split_once('\t')?;
        (!user.is_empty() && !token.is_empty()).then(|| (user.to_string(), token.to_string()))
    }

    pub fn set_account(&self, user: &str, token: &str) -> std::io::Result<()> {
        self.write_atomic(
            &self.dir.join("account.txt"),
            format!("{user}\t{token}\n").as_bytes(),
        )
    }

    pub fn forget_account(&self) {
        let _ = std::fs::remove_file(self.dir.join("account.txt"));
    }

    fn cache_path(&self, key: &str) -> PathBuf {
        let safe: String = key
            .chars()
            .map(
                |c| match c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    true => c,
                    false => '_',
                },
            )
            .collect();
        self.dir.join("cache").join(format!("{safe}.json"))
    }

    /// How far along each counting achievement was when last seen in the game (0-100), from
    /// `measured.txt`: `<game id><TAB><achievement>:<percent>,...`.
    pub fn measured(&self, game: u32) -> std::collections::HashMap<u32, f32> {
        let text = std::fs::read_to_string(self.dir.join("measured.txt")).unwrap_or_default();
        let mut out = std::collections::HashMap::new();
        for line in text.lines() {
            let Some((g, rest)) = line.split_once('\t') else {
                continue;
            };
            if g.parse::<u32>().ok() != Some(game) {
                continue;
            }
            for part in rest.split(',') {
                if let Some((id, pct)) = part.split_once(':') {
                    if let (Ok(id), Ok(pct)) = (id.parse::<u32>(), pct.parse::<f32>()) {
                        out.insert(id, pct.clamp(0.0, 100.0));
                    }
                }
            }
        }
        out
    }

    /// Note a game's counting achievements' progress (replacing its earlier line).
    pub fn set_measured(&self, game: u32, progress: &[(u32, f32)]) {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = ONE.lock();
        let path = self.dir.join("measured.txt");
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let mut lines: Vec<String> = text
            .lines()
            .filter(|l| l.split('\t').next().and_then(|g| g.parse::<u32>().ok()) != Some(game))
            .map(String::from)
            .collect();
        if !progress.is_empty() {
            let parts: Vec<String> = progress
                .iter()
                .map(|(id, p)| format!("{id}:{p:.0}"))
                .collect();
            lines.push(format!("{game}\t{}", parts.join(",")));
        }
        let mut body = lines.join("\n");
        body.push('\n');
        if body == text || (body.trim().is_empty() && !path.exists()) {
            return;
        }
        let _ = self.write_atomic(&path, body.as_bytes());
    }

    /// A badge picture on the card: `badges/<name>.png` (64x64, from RetroAchievements).
    pub fn badge_path(&self, name: &str) -> PathBuf {
        self.dir.join("badges").join(self.badge_file(name))
    }

    /// A badge's file name on the card (what `badge_path` ends in).
    pub fn badge_file(&self, name: &str) -> String {
        let safe: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        format!("{safe}.png")
    }

    /// Every badge file on the card, in one directory listing.
    pub fn badge_files(&self) -> HashSet<String> {
        std::fs::read_dir(self.dir.join("badges"))
            .map(|d| {
                d.filter_map(|e| e.ok()?.file_name().into_string().ok())
                    .filter(|n| n.ends_with(".png"))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn save_badge(&self, name: &str, png: &[u8]) {
        let _ = self.write_atomic(&self.badge_path(name), png);
    }

    pub fn cached(&self, key: &str) -> Option<Vec<u8>> {
        std::fs::read(self.cache_path(key)).ok()
    }

    /// How long ago a cached answer was saved. None when it isn't there, or its time is in the
    /// future (the clock was wrong when it was written): treat that as old.
    pub fn cached_age(&self, key: &str) -> Option<std::time::Duration> {
        std::fs::metadata(self.cache_path(key))
            .ok()?
            .modified()
            .ok()?
            .elapsed()
            .ok()
    }

    pub fn cache(&self, key: &str, body: &[u8]) {
        let _ = self.write_atomic(&self.cache_path(key), body);
    }

    pub fn local_unlocks(&self) -> Vec<LocalUnlock> {
        std::fs::read_to_string(self.dir.join("unlocks.txt"))
            .map(|t| t.lines().filter_map(LocalUnlock::parse).collect())
            .unwrap_or_default()
    }

    /// Note an unlock at once: it must survive a dead battery. The game is running, so the wait
    /// for the card (a third of a second) is left to a thread of its own.
    pub fn record_unlock(&self, u: &LocalUnlock) -> std::io::Result<()> {
        let have = self.local_unlocks();
        if have
            .iter()
            .any(|h| h.game == u.game && h.achievement == u.achievement)
        {
            return Ok(());
        }
        std::fs::create_dir_all(&self.dir)?;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("unlocks.txt"))?;
        f.write_all(u.line().as_bytes())?;
        let sync = f.try_clone()?;
        match std::thread::Builder::new()
            .name("slot-unlock-sync".into())
            .spawn(move || sync.sync_all())
        {
            Ok(_) => Ok(()),
            Err(_) => f.sync_all(),
        }
    }

    /// The server has this unlock now.
    pub fn mark_synced(&self, achievement: u32) {
        let mut all = self.local_unlocks();
        let mut changed = false;
        for u in all
            .iter_mut()
            .filter(|u| u.achievement == achievement && !u.synced)
        {
            u.synced = true;
            changed = true;
        }
        if changed {
            let text: String = all.iter().map(LocalUnlock::line).collect();
            let _ = self.write_atomic(&self.dir.join("unlocks.txt"), text.as_bytes());
        }
    }

    /// Unlocked achievement ids for a game: the server's list (cached) plus everything earned here.
    pub fn unlocked(&self, game: u32) -> BTreeSet<u32> {
        let mut ids: BTreeSet<u32> = self
            .cached(&format!("unlocks_{game}"))
            .and_then(|b| serde_json::from_slice::<Vec<u32>>(&b).ok())
            .unwrap_or_default()
            .into_iter()
            .collect();
        ids.extend(
            self.local_unlocks()
                .into_iter()
                .filter(|u| u.game == game)
                .map(|u| u.achievement),
        );
        ids
    }

    pub fn set_server_unlocks(&self, game: u32, ids: &[u32]) {
        if let Ok(body) = serde_json::to_vec(ids) {
            self.cache(&format!("unlocks_{game}"), &body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlocks_are_kept_once_and_marked_when_the_server_has_them() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::at(dir.path().to_path_buf());
        let u = LocalUnlock {
            game: 7,
            achievement: 42,
            when: 1_800_000_000,
            hash: "abc".into(),
            synced: false,
        };
        s.record_unlock(&u).unwrap();
        s.record_unlock(&u).unwrap();
        assert_eq!(s.local_unlocks(), vec![u.clone()]);
        s.set_server_unlocks(7, &[1, 2]);
        assert_eq!(
            s.unlocked(7).into_iter().collect::<Vec<_>>(),
            vec![1, 2, 42]
        );
        s.mark_synced(42);
        assert!(s.local_unlocks()[0].synced);
    }

    #[test]
    fn the_account_is_username_and_token() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::at(dir.path().to_path_buf());
        assert_eq!(s.account(), None);
        s.set_account("will", "tok").unwrap();
        assert_eq!(s.account(), Some(("will".into(), "tok".into())));
        s.forget_account();
        assert_eq!(s.account(), None);
    }
}

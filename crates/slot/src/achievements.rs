//! RetroAchievements glue: how slot talks to the server, which console a cart is, and each
//! ROM's hash (kept in `Saves/RetroAchievements/hashes.txt` so a ROM is read once).
//!
//! `hashes.txt` lines: `SYS/stem<TAB>hash<TAB>size:mtime`. A stamp of `-` pins the hash: for a
//! patched ROM (a translation), put the original ROM's hash there and it earns the original's
//! achievements. Any change to the file's size or modified time means it's hashed again (an RA
//! patch usually keeps the size).
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use slot_store::Platform;

pub const HASHES: &str = "Saves/RetroAchievements/hashes.txt";

/// RetroAchievements' console for a cart's system.
pub fn console(platform: Platform) -> Option<u32> {
    match platform.hardware() {
        Platform::Gba => Some(slot_ra::GAME_BOY_ADVANCE),
        Platform::Gb => Some(slot_ra::GAME_BOY),
        Platform::Gbc => Some(slot_ra::GAME_BOY_COLOR),
        #[allow(unreachable_patterns)]
        _ => None,
    }
}

fn key(platform: Platform, stem: &str) -> String {
    format!("{}/{stem}", platform.dir_name())
}

#[derive(Clone, Debug, PartialEq)]
struct Known {
    hash: String,
    /// "size:mtime" when hashed; None = pinned by hand.
    stamp: Option<String>,
}

fn read_table(root: &Path) -> HashMap<String, Known> {
    std::fs::read_to_string(root.join(HASHES))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            let (k, hash, stamp) = (f.next()?, f.next()?, f.next().unwrap_or("-"));
            (hash.len() == 32).then(|| {
                (
                    k.to_string(),
                    Known {
                        hash: hash.to_ascii_lowercase(),
                        stamp: (stamp != "-").then(|| stamp.to_string()),
                    },
                )
            })
        })
        .collect()
}

fn write_table(root: &Path, table: &HashMap<String, Known>) {
    let mut keys: Vec<&String> = table.keys().collect();
    keys.sort();
    let text: String = keys
        .into_iter()
        .map(|k| {
            let v = &table[k];
            let stamp = v.stamp.as_deref().unwrap_or("-");
            format!("{k}\t{}\t{stamp}\n", v.hash)
        })
        .collect();
    let path = root.join(HASHES);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// The hash already known for a cart (no ROM reading).
pub fn known_hash(root: &Path, platform: Platform, stem: &str) -> Option<String> {
    read_table(root)
        .remove(&key(platform, stem))
        .map(|k| k.hash)
}

fn stamp(rom: &Path) -> Option<String> {
    let meta = std::fs::metadata(rom).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    Some(format!("{}:{mtime}", meta.len()))
}

/// A cart's hash, reading the ROM only when it's new or has changed.
pub fn rom_hash(root: &Path, platform: Platform, stem: &str, rom: &Path) -> Option<String> {
    let mut table = read_table(root);
    let k = key(platform, stem);
    let now = stamp(rom)?;
    if let Some(known) = table.get(&k) {
        if known.stamp.as_ref().is_none_or(|s| *s == now) {
            return Some(known.hash.clone());
        }
    }
    let bytes = std::fs::read(rom).ok()?;
    let hash = slot_ra::rom_hash(&bytes);
    table.insert(
        k,
        Known {
            hash: hash.clone(),
            stamp: Some(now),
        },
    );
    write_table(root, &table);
    Some(hash)
}

static ACCOUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Gamebit signed in or out: the app picks the new account up on its next frame.
pub fn account_changed() {
    ACCOUNT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

pub fn account_generation() -> u64 {
    ACCOUNT.load(std::sync::atomic::Ordering::SeqCst)
}

/// The account on the card, without starting anything.
pub fn signed_in(root: &Path) -> bool {
    slot_ra::Store::on_card(root).account().is_some()
}

/// slot's web client for rc_client.
pub struct Web {
    agent: ureq::Agent,
}

impl Default for Web {
    fn default() -> Web {
        Web {
            agent: crate::update::agent(Duration::from_secs(20)),
        }
    }
}

impl slot_ra::Transport for Web {
    fn send(
        &self,
        url: &str,
        post: Option<&str>,
        content_type: Option<&str>,
        user_agent: &str,
    ) -> Result<(u16, Vec<u8>), String> {
        let read = |r: Result<ureq::http::Response<ureq::Body>, ureq::Error>| match r {
            Ok(mut res) => {
                let status = res.status().as_u16();
                let body = res
                    .body_mut()
                    .with_config()
                    .limit(16 << 20)
                    .read_to_vec()
                    .map_err(|e| e.to_string())?;
                Ok((status, body))
            }
            Err(ureq::Error::StatusCode(code)) => Ok((code, Vec::new())),
            // never log the error: the URL can carry the token
            Err(_) => Err("no answer".to_string()),
        };
        match post {
            Some(body) => read(
                self.agent
                    .post(url)
                    .header("User-Agent", user_agent)
                    .header(
                        "Content-Type",
                        content_type.unwrap_or("application/x-www-form-urlencoded"),
                    )
                    .send(body),
            ),
            None => read(self.agent.get(url).header("User-Agent", user_agent).call()),
        }
    }
}

/// Where a milestone usually falls in the story (0-1), from the achievement list alone: players
/// drop off steadily through a game, so the share who earned a milestone falls about
/// exponentially with how far in it is. Measured from the most-earned achievement (the start)
/// to the ending's (the win achievement, else the rarest milestone).
fn rarity_share(p: &slot_ra::GameProgress) -> Option<impl Fn(f32) -> Option<f32>> {
    let top = p.list.iter().map(|a| a.rarity).fold(0.0f32, f32::max);
    let story = || {
        p.list
            .iter()
            .filter(|a| a.kind.is_story() && a.rarity > 0.0)
    };
    let end = story()
        .find(|a| a.kind == slot_ra::Kind::Win)
        .or_else(|| story().min_by(|a, b| a.rarity.total_cmp(&b.rarity)))?
        .rarity;
    let span = (top / end).ln();
    (top > 0.0 && span > 0.2)
        .then_some(move |r: f32| (r > 0.0).then(|| ((top / r).ln() / span).clamp(0.0, 1.0)))
}

/// How far into the story you are, for the time-left estimate: milestones reached, where your
/// furthest and next ones usually fall (RetroAchievements' median unlock times when
/// `Saves/RetroAchievements/times.txt` has them, else from how rare each is), your play time when
/// you reached the furthest one, and how much of the rest (the 100%) is done.
pub fn story_of(
    p: &slot_ra::GameProgress,
    times: Option<&slot_store::RaTimes>,
    record: &slot_store::PlayRecord,
) -> Option<slot_store::Story> {
    let (reached, total) = p.story()?;
    let story: Vec<&slot_ra::Listed> = p.list.iter().filter(|a| a.kind.is_story()).collect();
    // RetroAchievements' clock: its median time to beat, else its latest milestone's median
    let beat = times.and_then(|t| {
        t.beat.or_else(|| {
            story
                .iter()
                .filter_map(|a| t.ach.get(&a.id).copied())
                .reduce(f32::max)
        })
    });
    let by_rarity = rarity_share(p);
    let share = |a: &slot_ra::Listed| -> Option<f32> {
        let timed = times
            .zip(beat)
            .and_then(|(t, b)| t.ach.get(&a.id).map(|m| (m / b).clamp(0.0, 1.0)));
        timed.or_else(|| by_rarity.as_ref().and_then(|f| f(a.rarity)))
    };
    let furthest = story
        .iter()
        .filter(|a| a.got)
        .filter_map(|a| share(a).map(|s| (a.id, s)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let last_share = furthest.map(|f| f.1);
    let next_share = story
        .iter()
        .filter(|a| !a.got)
        .filter_map(|a| share(a))
        .filter(|s| last_share.is_none_or(|l| *s >= l))
        .reduce(f32::min);
    let last_played = furthest
        .and_then(|(id, _)| record.milestones.get(&id))
        .map(|secs| *secs as f32 / 3600.0);
    // the rest of the set, by points, counting achievements by how far along they are
    let (mut done, mut all) = (0.0f32, 0.0f32);
    for a in p.list.iter().filter(|a| !a.kind.is_story()) {
        let w = a.points.max(1) as f32;
        all += w;
        done += w * match a.got {
            true => 1.0,
            false => a.measured / 100.0,
        };
    }
    Some(slot_store::Story {
        reached,
        total,
        last_share,
        next_share,
        last_played,
        extras_done: (all > 0.0).then(|| done / all),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rom_is_hashed_once_and_a_pinned_hash_wins() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let rom = root.join("Games/GBA/Game.gba");
        std::fs::create_dir_all(rom.parent().unwrap()).unwrap();
        std::fs::write(&rom, b"abc").unwrap();
        let h = rom_hash(root, Platform::Gba, "Game", &rom).unwrap();
        assert_eq!(h, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            known_hash(root, Platform::Gba, "Game").as_deref(),
            Some(h.as_str())
        );
        // the ROM changes: hashed again
        std::fs::write(&rom, b"abcd").unwrap();
        let h2 = rom_hash(root, Platform::Gba, "Game", &rom).unwrap();
        assert_ne!(h2, h);
        // patched in place, same size, newer date (an RA patch): hashed again
        std::fs::write(&rom, b"wxyz").unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(&rom)
            .unwrap()
            .set_modified(later)
            .unwrap();
        let h3 = rom_hash(root, Platform::Gba, "Game", &rom).unwrap();
        assert_ne!(h3, h2);
        assert_eq!(h3, slot_ra::rom_hash(b"wxyz"));
        // a patched ROM pinned to its original's hash
        std::fs::write(
            root.join(HASHES),
            "GBA/Game\tC5780D2CD4873E19434E54595722ED5D\t-\n",
        )
        .unwrap();
        assert_eq!(
            rom_hash(root, Platform::Gba, "Game", &rom).as_deref(),
            Some("c5780d2cd4873e19434e54595722ed5d")
        );
    }
}

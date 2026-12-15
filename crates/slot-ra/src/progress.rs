//! How far along a game you are, from the card alone (no game loaded, no network): the cached
//! achievement list for the ROM's hash plus your unlocks.
use crate::client::Kind;
use crate::store::Store;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameProgress {
    pub game: u32,
    pub title: String,
    pub total: u32,
    pub unlocked: u32,
    pub points: u32,
    pub points_unlocked: u32,
    /// Story milestones (progression + win achievements) in the set.
    pub story_total: u32,
    pub story_reached: u32,
    /// The win achievement is unlocked.
    pub beaten: bool,
    /// Your unlocks, newest first when times are known: (title, unix time or 0).
    pub recent: Vec<(String, i64)>,
    /// Every achievement in the set's own order.
    pub list: Vec<Listed>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub id: u32,
    pub title: String,
    pub points: u32,
    /// Share of the game's players (casual) who have it, 0-100; 0 when unknown.
    pub rarity: f32,
    /// How far along a counting achievement is (0-100), as last seen in the game.
    pub measured: f32,
    pub kind: Kind,
    pub got: bool,
    /// When it was unlocked on this slot (unix), 0 if unknown or locked.
    pub when: i64,
}

impl GameProgress {
    /// (reached, total) for the time-left estimate, when the set tags its story.
    pub fn story(&self) -> Option<(u32, u32)> {
        (self.story_total >= 3).then(|| match self.beaten {
            true => (self.story_total, self.story_total),
            false => (
                self.story_reached.min(self.story_total - 1),
                self.story_total,
            ),
        })
    }
}

pub fn game_progress(store: &Store, hash: &str) -> Option<GameProgress> {
    let body = store.cached(&format!("sets_{hash}"))?;
    let v: serde_json::Value = serde_json::from_slice(&body).ok()?;
    let game = v["GameId"].as_u64()? as u32;
    let unlocked = store.unlocked(game);
    let measured = store.measured(game);
    let times: std::collections::HashMap<u32, i64> = store
        .local_unlocks()
        .into_iter()
        .filter(|u| u.game == game)
        .map(|u| (u.achievement, u.when))
        .collect();
    let mut p = GameProgress {
        game,
        title: v["Title"].as_str().unwrap_or_default().to_string(),
        ..Default::default()
    };
    let sets = v["Sets"].as_array()?;
    let core = sets
        .iter()
        .find(|s| s["Type"].as_str() == Some("core"))
        .or(sets.first())?;
    for a in core["Achievements"].as_array().into_iter().flatten() {
        // 3 = core; 5 = unofficial (not counted)
        if a["Flags"].as_u64() != Some(3) {
            continue;
        }
        let id = a["ID"].as_u64().unwrap_or(0) as u32;
        let points = a["Points"].as_u64().unwrap_or(0) as u32;
        let kind = Kind::from_name(a["Type"].as_str().unwrap_or(""));
        let got = unlocked.contains(&id);
        let title = a["Title"].as_str().unwrap_or_default().to_string();
        let when = times.get(&id).copied().filter(|_| got).unwrap_or(0);
        p.list.push(Listed {
            id,
            points,
            rarity: a["Rarity"].as_f64().unwrap_or(0.0) as f32,
            measured: measured.get(&id).copied().unwrap_or(0.0),
            title: title.clone(),
            kind,
            got,
            when,
        });
        p.total += 1;
        p.points += points;
        if kind.is_story() {
            p.story_total += 1;
        }
        if got {
            p.unlocked += 1;
            p.points_unlocked += points;
            if kind.is_story() {
                p.story_reached += 1;
            }
            if kind == Kind::Win {
                p.beaten = true;
            }
            p.recent.push((title, when));
        }
    }
    p.recent.sort_by_key(|r| std::cmp::Reverse(r.1));
    Some(p)
}

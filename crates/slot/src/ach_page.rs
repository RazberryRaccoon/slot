//! The in-game menu's Achievements page: what's on it and how the cursor moves. Drawing is
//! `slot_ui::achievements_face`; the picture is made in the frontend whenever `dirty` is set.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use slot_gfx::TexId;
use slot_ra::{Achievement, Kind};

pub struct AchPage {
    pub game: String,
    pub rows: Vec<Achievement>,
    badges: HashMap<String, (Vec<u8>, u32, u32)>,
    pub selected: usize,
    pub top: usize,
    /// Hidden story milestones you've peeked at with Y, until you leave the page.
    peeked: HashSet<u32>,
    pub stats: Vec<String>,
    pub trail: Option<slot_ui::AchTrail>,
    pub dirty: bool,
    pub face: Option<(TexId, u32, u32)>,
}

impl AchPage {
    /// Earned ones first (newest first), then the rest, the most commonly earned first, so the
    /// next easy one is near the top.
    pub fn new(
        game: String,
        mut rows: Vec<Achievement>,
        root: Option<&Path>,
        stats: Vec<String>,
        trail: Option<slot_ui::AchTrail>,
    ) -> AchPage {
        rows.sort_by(|a, b| {
            b.unlocked.cmp(&a.unlocked).then_with(|| match a.unlocked {
                true => b.unlock_time.cmp(&a.unlock_time),
                false => b
                    .rarity
                    .partial_cmp(&a.rarity)
                    .unwrap_or(std::cmp::Ordering::Equal),
            })
        });
        let mut badges = HashMap::new();
        if let Some(root) = root {
            let store = slot_ra::Store::on_card(root);
            for a in &rows {
                if badges.contains_key(&a.badge) || a.badge.is_empty() {
                    continue;
                }
                if let Some(img) = slot_ui::decode_png(&store.badge_path(&a.badge)) {
                    badges.insert(a.badge.clone(), img);
                }
            }
        }
        AchPage {
            game,
            rows,
            badges,
            selected: 0,
            top: 0,
            peeked: HashSet::new(),
            stats,
            trail,
            dirty: true,
            face: None,
        }
    }

    /// A locked story milestone you haven't peeked at: its name could spoil the story.
    pub fn hidden(&self, a: &Achievement) -> bool {
        !a.unlocked
            && matches!(a.kind, Kind::Progression | Kind::Win)
            && !self.peeked.contains(&a.id)
    }

    pub fn selected_hidden(&self) -> bool {
        self.rows.get(self.selected).is_some_and(|a| self.hidden(a))
    }

    /// Y on a hidden one shows it; Y again hides it.
    pub fn peek(&mut self) -> bool {
        let Some(a) = self.rows.get(self.selected) else {
            return false;
        };
        if a.unlocked || !matches!(a.kind, Kind::Progression | Kind::Win) {
            return false;
        }
        if !self.peeked.insert(a.id) {
            self.peeked.remove(&a.id);
        }
        self.dirty = true;
        true
    }

    /// Move by `by` rows (a page with L/R), keeping the cursor in view. False at the ends.
    pub fn step(&mut self, by: isize, in_view: usize) -> bool {
        let last = self.rows.len().saturating_sub(1) as isize;
        let to = (self.selected as isize + by).clamp(0, last) as usize;
        if to == self.selected {
            return false;
        }
        self.selected = to;
        if to < self.top {
            self.top = to;
        } else if to >= self.top + in_view {
            self.top = to + 1 - in_view;
        }
        self.dirty = true;
        true
    }

    pub fn summary(&self) -> (u32, u32, u32, u32) {
        let total = self.rows.len() as u32;
        let unlocked = self.rows.iter().filter(|a| a.unlocked).count() as u32;
        let points = self
            .rows
            .iter()
            .filter(|a| a.unlocked)
            .map(|a| a.points)
            .sum();
        let all = self.rows.iter().map(|a| a.points).sum();
        (unlocked, total, points, all)
    }

    /// The face to draw, `w` x `h`.
    pub fn draw(&self, w: u32, h: u32) -> slot_ui::UndoFace {
        let rows: Vec<slot_ui::AchRowView> = self
            .rows
            .iter()
            .map(|a| slot_ui::AchRowView {
                title: &a.title,
                description: &a.description,
                points: a.points,
                unlocked: a.unlocked,
                rarity: a.rarity,
                hidden: self.hidden(a),
                measured: a.measured_percent,
                tag: match a.kind {
                    Kind::Progression => Some("Story"),
                    Kind::Win => Some("Finale"),
                    Kind::Missable => Some("Missable"),
                    Kind::Standard => None,
                },
                badge: self
                    .badges
                    .get(&a.badge)
                    .map(|(rgba, w, h)| (rgba.as_slice(), *w, *h)),
            })
            .collect();
        let (unlocked, total, points, points_total) = self.summary();
        slot_ui::achievements_face(
            w,
            h,
            &slot_ui::AchPageView {
                game: &self.game,
                unlocked,
                total,
                points,
                points_total,
                stats: &self.stats,
                trail: self.trail,
                rows: &rows,
                selected: self.selected,
                top: self.top,
            },
        )
    }
}

/// RetroAchievements' play-time stats as one line: "Beaten by 10.9% in 18h 16m · 100% by 0.9% in 27h 38m".
pub fn stats_line(t: &slot_store::RaTimes) -> Option<String> {
    let share = |n: u32| match t.players {
        0 => String::new(),
        p => {
            let pct = n as f32 * 100.0 / p as f32;
            match pct < 20.0 {
                true => format!(" {pct:.1}%"),
                false => format!(" {pct:.0}%"),
            }
        }
    };
    let time = |h: f32| slot_store::play_time_text((h * 3600.0) as u64);
    let mut parts = Vec::new();
    if let Some(b) = t.beat {
        parts.push(format!("Beaten by{} in {}", share(t.beat_n), time(b)));
    }
    if let Some(c) = t.complete {
        parts.push(format!("100% by{} in {}", share(t.complete_n), time(c)));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

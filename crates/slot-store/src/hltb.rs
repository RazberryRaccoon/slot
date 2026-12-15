//! How long a game takes to beat: `Saves/hltb.txt`, made on a computer from
//! HowLongToBeat.com's numbers (slot never goes online for them).
//!
//! ```text
//! GBA/Advance Wars (USA) (Rev 1)<TAB>main=15.7<TAB>plus=21.2<TAB>all=33.8<TAB>polled=824<TAB>name=Advance Wars
//! ```
//!
//! Hours: `main` the story, `plus` story and extras, `all` everything (100%).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::Platform;

pub const HLTB_FILE: &str = "hltb.txt";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hltb {
    pub main: f32,
    pub plus: Option<f32>,
    pub all: Option<f32>,
    /// How many players' times the numbers come from.
    pub polled: Option<u32>,
    pub name: Option<String>,
    /// RetroAchievements' own casual play-time stats, when `Saves/RetroAchievements/times.txt`
    /// has them. `main` and `all` above already have them blended in.
    pub ra: Option<RaTimes>,
}

/// RetroAchievements' casual "Playtime Stats" for one game, fetched on a computer by
/// `setup/tools/ra_times.py` into `Saves/RetroAchievements/times.txt`:
///
/// ```text
/// GBA/Golden Sun (USA)<TAB>game=1835<TAB>players=16964<TAB>beat=18.27<TAB>beat_n=1851<TAB>complete=27.63<TAB>complete_n=150
/// ```
///
/// Hours are medians. `players` = everyone who unlocked at least one achievement; `beat_n` and
/// `complete_n` = how many of them beat the game / earned every achievement. `ach` = each
/// achievement's median play time at unlock, `<id>:<hours>` joined by commas (only those with
/// enough players behind them).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RaTimes {
    /// Achievement id -> typical play hours when players unlock it.
    pub ach: HashMap<u32, f32>,
    pub game: u32,
    pub players: u32,
    pub beat: Option<f32>,
    pub beat_n: u32,
    pub complete: Option<f32>,
    pub complete_n: u32,
}

pub const RA_TIMES_FILE: &str = "times.txt";

pub fn ra_times_path(root: &Path) -> PathBuf {
    root.join("Saves")
        .join("RetroAchievements")
        .join(RA_TIMES_FILE)
}

impl RaTimes {
    pub fn parse_table(text: &str) -> HashMap<String, RaTimes> {
        let mut out = HashMap::new();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let mut fields = line.split('\t');
            let Some(name) = fields.next().filter(|n| n.contains('/')) else {
                continue;
            };
            let mut t = RaTimes::default();
            for field in fields {
                let Some((k, v)) = field.split_once('=') else {
                    continue;
                };
                let hours = v.parse::<f32>().ok().filter(|n| n.is_finite() && *n > 0.0);
                let n = v.parse::<u32>().unwrap_or(0);
                match k {
                    "game" => t.game = n,
                    "players" => t.players = n,
                    "beat" => t.beat = hours,
                    "beat_n" => t.beat_n = n,
                    "complete" => t.complete = hours,
                    "complete_n" => t.complete_n = n,
                    "ach" => {
                        for part in v.split(',') {
                            if let Some((id, h)) = part.split_once(':') {
                                if let (Ok(id), Ok(h)) = (id.parse::<u32>(), h.parse::<f32>()) {
                                    if h.is_finite() && h > 0.0 {
                                        t.ach.insert(id, h);
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            out.insert(name.to_string(), t);
        }
        out
    }
}

/// How much a time from `n` people counts: a handful of players says little, and past a few
/// hundred more players add nothing.
fn trust(n: u32) -> f32 {
    n.min(500) as f32
}

/// A trusted blend of two medians, either of which may be missing.
fn blend(a: Option<f32>, a_n: u32, b: Option<f32>, b_n: u32) -> Option<f32> {
    match (a, b) {
        (Some(a), Some(b)) => {
            let (wa, wb) = (trust(a_n).max(1.0), trust(b_n));
            Some((a * wa + b * wb) / (wa + wb))
        }
        (a, b) => a.or(b),
    }
}

/// Fewest players whose times RetroAchievements' medians need before slot uses them.
const RA_MIN_PLAYERS: u32 = 5;

impl Hltb {
    /// The finish line for a player: the story, until they've played past it.
    pub fn goal(&self, played_hours: f32) -> f32 {
        let mut goal = self.main;
        for next in [self.plus, self.all].into_iter().flatten() {
            if played_hours >= goal && next > goal {
                goal = next;
            }
        }
        goal
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HltbTable {
    games: HashMap<String, Hltb>,
}

pub fn hltb_path(root: &Path) -> PathBuf {
    root.join("Saves").join(HLTB_FILE)
}

impl HltbTable {
    pub fn get(&self, platform: Platform, stem: &str) -> Option<&Hltb> {
        self.games
            .get(&format!("{}/{stem}", platform.hardware().dir_name()))
    }

    pub fn len(&self) -> usize {
        self.games.len()
    }

    pub fn is_empty(&self) -> bool {
        self.games.is_empty()
    }

    pub fn parse(text: &str) -> HltbTable {
        let mut games = HashMap::new();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let mut fields = line.split('\t');
            let Some(name) = fields.next().filter(|n| n.contains('/')) else {
                continue;
            };
            let mut h = Hltb::default();
            for field in fields {
                let Some((k, v)) = field.split_once('=') else {
                    continue;
                };
                let hours = v.parse::<f32>().ok().filter(|n| n.is_finite() && *n > 0.0);
                match k {
                    "main" => h.main = hours.unwrap_or(0.0),
                    "plus" => h.plus = hours,
                    "all" => h.all = hours,
                    "polled" => h.polled = v.parse().ok(),
                    "name" => h.name = Some(v.to_string()),
                    _ => {}
                }
            }
            if h.main > 0.0 {
                games.insert(name.to_string(), h);
            }
        }
        HltbTable { games }
    }
}

impl HltbTable {
    /// Blend RetroAchievements' medians into How Long to Beat's, each weighed by how many players
    /// they come from: the story by "beat the game", 100% by "completed". A game How Long to Beat
    /// doesn't know gets RetroAchievements' times alone.
    pub fn blend_ra(&mut self, ra: HashMap<String, RaTimes>) {
        for (name, t) in ra {
            let beat = t.beat.filter(|_| t.beat_n >= RA_MIN_PLAYERS);
            let complete = t.complete.filter(|_| t.complete_n >= RA_MIN_PLAYERS);
            let h = self.games.entry(name).or_default();
            let polled = h.polled.unwrap_or(20);
            let main = (h.main > 0.0).then_some(h.main);
            h.main = blend(main, polled, beat, t.beat_n).unwrap_or(0.0);
            // blending can move the story past the other two: keep story <= extras <= 100%
            // (never with clamp(): it panics when its bounds cross)
            h.all = blend(h.all, polled, complete, t.complete_n).map(|a| a.max(h.main));
            h.plus = h.plus.map(|p| {
                let p = p.max(h.main);
                h.all.map_or(p, |a| p.min(a))
            });
            h.ra = Some(t);
        }
        // the rest of slot counts on story hours being there
        self.games.retain(|_, h| h.main > 0.0);
    }
}

/// The card's table, with RetroAchievements' times blended in; empty when there are no files.
pub fn read_hltb(root: &Path) -> HltbTable {
    let mut table = std::fs::read_to_string(hltb_path(root))
        .map(|t| HltbTable::parse(&t))
        .unwrap_or_default();
    if let Ok(text) = std::fs::read_to_string(ra_times_path(root)) {
        table.blend_ra(RaTimes::parse_table(&text));
    }
    table
}

/// What's known about how far into the story you are, from RetroAchievements' story milestones
/// (progression and win achievements).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Story {
    pub reached: u32,
    pub total: u32,
    /// Where your furthest milestone usually falls, as a share of the story (0-1):
    /// RetroAchievements' median unlock time for it over its median time to beat. `None` when
    /// RetroAchievements has no times for it (then milestones count as evenly spread).
    pub last_share: Option<f32>,
    /// The same for the next milestone you haven't reached: you can't be past it yet.
    pub next_share: Option<f32>,
    /// Your play hours when you reached the furthest one, when slot saw it happen.
    pub last_played: Option<f32>,
    /// How much of the rest of the set is done (0-1): the achievements that aren't story
    /// milestones, by points, counting achievements by how far along they are. Steers the 100%.
    pub extras_done: Option<f32>,
}

impl From<(u32, u32)> for Story {
    fn from((reached, total): (u32, u32)) -> Story {
        Story {
            reached,
            total,
            ..Default::default()
        }
    }
}

impl Story {
    pub fn done(&self) -> bool {
        self.total > 0 && self.reached >= self.total
    }
}

/// The one estimate everything shows (the in-game line, the Achievements page, the receipt and
/// the back of the cart), so they always agree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    /// Where you stand on the typical timeline, in hours: the trail's "you" dot. With story
    /// milestones this is where they put you, not how long you've played.
    pub along: f32,
    /// Hours left to `goal` at your pace.
    pub left: f32,
    goal: Goal,
}

/// How long is left, and where you are.
///
/// Story first. With milestones: your furthest one puts you on the typical timeline (where
/// players usually reach it, from RetroAchievements' median unlock times, else its place in the
/// list). Your pace is your hours there over the typical hours there; it earns trust as you go
/// (up to three quarters, so the typical time always keeps a say). Play since then moves you on
/// at your pace, but never past the next milestone you haven't reached. Time left = the story
/// still ahead of you, at your pace. Without milestones: story hours minus hours played.
///
/// Once the story is done (or played past, without milestones) the goal moves to the extras,
/// then 100%, by hours.
pub fn estimate(h: &Hltb, played_secs: u64, story: Option<Story>) -> Estimate {
    let played = played_secs as f32 / 3600.0;
    let m = h.main;
    if let Some(s) = story.filter(|s| s.total > 0 && !s.done()) {
        let t = s.total as f32;
        let (last, next) = match (s.reached, s.last_share) {
            (0, _) => (0.0, s.next_share.unwrap_or(0.95)),
            (_, Some(l)) => (l, s.next_share.unwrap_or(0.97)),
            (r, None) => {
                let l = r as f32 / t;
                (l, (l + 1.5 / t).min(0.97))
            }
        };
        let unit = |v: f32| match v.is_finite() {
            true => v.clamp(0.0, 0.99),
            false => 0.0,
        };
        let (last, next) = (unit(last), unit(next));
        let next = next.max(last);
        let pace = match last > 0.0 {
            true => {
                let anchor = s.last_played.unwrap_or(played).max(0.01);
                let yours = (anchor / (m * last)).clamp(0.25, 4.0);
                let w = 0.75 * (last / 0.3).min(1.0);
                w * yours + (1.0 - w)
            }
            false => 1.0,
        };
        let start = m * last;
        let along = match (last > 0.0, s.last_played) {
            (false, _) => played,
            (true, Some(lp)) => start + (played - lp).max(0.0) / pace,
            (true, None) => start,
        }
        .min(m * next)
        .max(start);
        let left = ((m - along) * pace).max(m * 0.03);
        return Estimate {
            along,
            left,
            goal: Goal::Story,
        };
    }
    let done = story.is_some_and(|s| s.done());
    let goal = match done {
        // story beaten: aim for whatever comes after it, even if hours say otherwise
        true => [h.plus, h.all]
            .into_iter()
            .flatten()
            .find(|g| *g > played)
            .or(h.all.or(h.plus))
            .unwrap_or(h.main),
        false => h.goal(played),
    };
    let what = match goal {
        g if g == h.main && !done => Goal::Story,
        g if Some(g) == h.plus => Goal::Extras,
        _ => Goal::All,
    };
    // past the story and aiming for 100%: the rest of the achievements say how far along it you
    // are; your pace over that stretch earns trust as you go, as with the story
    if let (true, Goal::All, Some(all), Some(c)) =
        (done, what, h.all, story.and_then(|s| s.extras_done))
    {
        if all > m {
            let c = c.clamp(0.0, 1.0);
            let along = m + (all - m) * c;
            let yours = (played / along.max(0.01)).clamp(0.25, 4.0);
            let w = 0.75 * (c / 0.3).min(1.0);
            let pace = w * yours + (1.0 - w);
            return Estimate {
                along: along.max(m),
                left: ((all - along) * pace).max(0.0),
                goal: Goal::All,
            };
        }
    }
    Estimate {
        along: match done {
            true => played.max(m),
            false => played,
        },
        left: goal - played,
        goal: what,
    }
}

/// What's left and what of.
fn left_and_what(h: &Hltb, played_secs: u64, story: Option<Story>) -> (f32, Goal) {
    let e = estimate(h, played_secs, story);
    (e.left, e.goal)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    Story,
    Extras,
    All,
}

/// "About 3 hours of story left", "About 40 minutes left for the extras": a light line for
/// the in-game menu. `story` = (milestones reached, milestones in all) when known.
pub fn time_left_text(h: &Hltb, played_secs: u64, story: Option<Story>) -> String {
    let (left, goal) = left_and_what(h, played_secs, story);
    let what = match goal {
        Goal::Story => "of story left",
        Goal::Extras => "left for the extras",
        Goal::All => "left to 100%",
    };
    if left <= 0.0 {
        return "You've played past everything people time".to_string();
    }
    match left {
        l if l < 0.75 => format!("About {} minutes {what}", round_to(l * 60.0, 5.0)),
        l if l < 1.5 => format!("About an hour {what}"),
        l if l < 10.0 => format!("About {:.0} hours {what}", l),
        l => format!("About {} hours {what}", round_to(l, 5.0)),
    }
}

/// The same, short enough for one line under the barcode on the back of a cart:
/// "15 hrs of story left", "40 min left for the extras", "past everything".
pub fn time_left_short(h: &Hltb, played_secs: u64, story: Option<Story>) -> String {
    let (left, goal) = left_and_what(h, played_secs, story);
    if left <= 0.0 {
        return "Played past it all".to_string();
    }
    let what = match goal {
        Goal::Story => "of story left",
        Goal::Extras => "left for extras",
        Goal::All => "left to 100%",
    };
    format!("{} {what}", short_hours(left))
}

/// "8 of 25 story milestones", "Story beaten": RetroAchievements' word on how far in you are.
pub fn milestones_text(story: (u32, u32)) -> String {
    let (reached, total) = story;
    match reached >= total {
        true => "Story beaten".to_string(),
        false => format!("{reached} of {total} story milestones"),
    }
}

/// A friendly line about how long the story is ("A weekend's worth"), as Library says it.
pub fn length_mood(main: f32) -> &'static str {
    match main {
        m if m <= 0.0 => "",
        m if m < 0.75 => "Shorter than a lunch break",
        m if m < 2.0 => "One sitting, start to credits",
        m if m < 4.0 => "An evening's adventure",
        m if m < 8.0 => "A weekend's worth",
        m if m < 15.0 => "About a week of evenings",
        m if m < 30.0 => "A few weeks of evenings",
        m if m < 60.0 => "A whole season of play",
        _ => "Clear your calendar",
    }
}

/// Where someone who has played this long probably is ("About halfway"); "" before they start.
pub fn progress_phrase(h: &Hltb, played_hours: f32) -> &'static str {
    if h.main <= 0.0 || played_hours <= 0.05 {
        return "";
    }
    match played_hours / h.main {
        f if f < 0.15 => "Just setting out",
        f if f < 0.4 => "About a third of the way",
        f if f < 0.62 => "About halfway through",
        f if f < 0.85 => "Most of the way there",
        f if f < 1.05 => "The credits can't be far off",
        _ if h.plus.is_some_and(|p| p > h.main && played_hours < p) => {
            "Past the story. Extras next?"
        }
        _ if h.all.is_some_and(|a| played_hours < a) => "Deep in completionist country",
        _ => "Longer than most completionists",
    }
}

/// "40 min", "1 hr", "6 hrs", "15 hrs": rounded like the in-game menu's line.
pub fn short_hours(h: f32) -> String {
    match h {
        l if l < 0.75 => format!("{} min", round_to(l * 60.0, 5.0)),
        l if l < 1.5 => "1 hr".to_string(),
        l if l < 10.0 => format!("{:.0} hrs", l),
        l => format!("{} hrs", round_to(l, 5.0)),
    }
}

fn round_to(n: f32, step: f32) -> u32 {
    ((n / step).round() * step).max(step) as u32
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_receipt_words_follow_library() {
        let h = super::Hltb {
            main: 15.5,
            plus: Some(19.2),
            all: Some(25.0),
            ..Default::default()
        };
        assert_eq!(super::length_mood(h.main), "A few weeks of evenings");
        assert_eq!(super::progress_phrase(&h, 5.0), "About a third of the way");
        assert_eq!(super::progress_phrase(&h, 0.0), "");
        assert_eq!(
            super::progress_phrase(&h, 17.0),
            "Past the story. Extras next?"
        );
        assert_eq!(
            super::progress_phrase(&h, 40.0),
            "Longer than most completionists"
        );
    }

    use super::*;

    const TEXT: &str = "# comment\nGBA/Golden Sun (USA)\tmain=23\tplus=28.5\tall=40\tpolled=900\tname=Golden Sun\nGB/Bad\tmain=x\n";

    #[test]
    fn a_line_reads_into_hours() {
        let t = HltbTable::parse(TEXT);
        let h = t.get(Platform::Gba, "Golden Sun (USA)").unwrap();
        assert_eq!((h.main, h.plus, h.all), (23.0, Some(28.5), Some(40.0)));
        assert_eq!(h.polled, Some(900));
        assert_eq!(t.len(), 1, "a line without story hours is skipped");
    }

    #[test]
    fn a_long_retroachievements_story_never_crosses_the_100_percent() {
        // the card that crashed 1.16.0.9: RA's beat time pushed the story past HLTB's 100%
        let mut t = HltbTable::parse("GBA/x\tmain=4\tplus=5\tall=5.46\tpolled=10\n");
        let ra = RaTimes::parse_table("GBA/x\tgame=1\tbeat=9\tbeat_n=40\n");
        t.blend_ra(ra);
        let h = t.get(Platform::Gba, "x").unwrap();
        assert!(h.main > 5.46, "story {}", h.main);
        assert!(h.plus.unwrap() >= h.main && h.all.unwrap() >= h.plus.unwrap());
        for played in [0, 3600, 36_000, 360_000] {
            for reached in 0..4 {
                let story = Story {
                    reached,
                    total: 3,
                    last_share: Some(f32::NAN),
                    next_share: Some(f32::INFINITY),
                    ..Default::default()
                };
                let e = estimate(h, played, Some(story));
                assert!(e.left.is_finite() && e.along.is_finite());
            }
        }
    }

    #[test]
    fn retroachievements_times_blend_by_how_many_played() {
        let mut t = HltbTable::parse(TEXT);
        let ra = RaTimes::parse_table(
            "GBA/Golden Sun (USA)\tgame=1\tplayers=9000\tbeat=30\tbeat_n=500\tcomplete=50\tcomplete_n=3\n\
             GBA/Only On RA\tgame=2\tplayers=40\tbeat=6\tbeat_n=10\n\
             GBA/Too Few\tgame=3\tplayers=4\tbeat=6\tbeat_n=2\n",
        );
        t.blend_ra(ra);
        let g = t.get(Platform::Gba, "Golden Sun (USA)").unwrap();
        assert!(g.main > 23.0 && g.main < 30.0, "{}", g.main);
        assert_eq!(g.all, Some(40.0), "three players' 100% is too few to count");
        assert_eq!(g.ra.as_ref().unwrap().players, 9000);
        assert_eq!(t.get(Platform::Gba, "Only On RA").unwrap().main, 6.0);
        assert!(t.get(Platform::Gba, "Too Few").is_none());
    }

    #[test]
    fn typical_unlock_times_place_you_and_set_your_pace() {
        let h = Hltb {
            main: 20.0,
            ..Default::default()
        };
        let story = Story {
            reached: 3,
            total: 10,
            last_share: Some(0.5),
            next_share: Some(0.7),
            last_played: Some(8.0),
            extras_done: None,
        };
        // players usually reach it at 10 h; you did at 8 h, and have played 1 h since
        let e = estimate(&h, 9 * 3600, Some(story));
        assert!((e.along - (10.0 + 1.0 / 0.85)).abs() < 0.01, "{}", e.along);
        assert!(
            (e.left - (20.0 - e.along) * 0.85).abs() < 0.01,
            "{}",
            e.left
        );
        // lots of play since doesn't carry you past the next milestone
        let e = estimate(&h, 60 * 3600, Some(story));
        assert!((e.along - 14.0).abs() < 0.01, "{}", e.along);
        // the same milestone reached slowly means more left
        let slow = Story {
            last_played: Some(14.0),
            ..story
        };
        assert!(estimate(&h, 14 * 3600, Some(slow)).left > 10.0);
    }

    #[test]
    fn the_rest_of_the_achievements_steer_the_100_percent() {
        let h = Hltb {
            main: 20.0,
            all: Some(40.0),
            ..Default::default()
        };
        let story = Story {
            reached: 10,
            total: 10,
            extras_done: Some(0.5),
            ..Default::default()
        };
        let e = estimate(&h, 35 * 3600, Some(story));
        assert_eq!(e.along, 30.0);
        assert!((e.left - 11.25).abs() < 0.01, "{}", e.left);
        assert_eq!(
            time_left_short(&h, 35 * 3600, Some(story)),
            "10 hrs left to 100%"
        );
    }

    #[test]
    fn gba_video_finds_gba_hours() {
        let t = HltbTable::parse(TEXT);
        assert!(t.get(Platform::Gbav, "Golden Sun (USA)").is_some());
    }

    #[test]
    fn the_goal_moves_on_once_the_story_is_done() {
        let h = HltbTable::parse(TEXT)
            .get(Platform::Gba, "Golden Sun (USA)")
            .cloned()
            .unwrap();
        assert_eq!(h.goal(5.0), 23.0);
        assert_eq!(h.goal(24.0), 28.5);
        assert_eq!(h.goal(30.0), 40.0);
    }

    #[test]
    fn milestones_steer_the_time_left() {
        let h = Hltb {
            main: 15.5,
            plus: Some(19.2),
            all: Some(25.0),
            ..Default::default()
        };
        let five = 5 * 3600;
        // on a typical pace, milestones agree with How Long to Beat
        assert_eq!(
            time_left_short(&h, five, Some((8, 25).into())),
            "10 hrs of story left"
        );
        // slower than most: more left than hours alone would say
        assert_eq!(
            time_left_short(&h, five, Some((3, 25).into())),
            "20 hrs of story left"
        );
        // quicker: less
        assert_eq!(
            time_left_short(&h, five, Some((15, 25).into())),
            "4 hrs of story left"
        );
        // no milestones yet: How Long to Beat's time
        assert_eq!(
            time_left_short(&h, five, Some((0, 25).into())),
            "10 hrs of story left"
        );
        // story beaten: on to the extras, whatever the hours say
        assert_eq!(
            time_left_short(&h, five, Some((25, 25).into())),
            "15 hrs left for extras"
        );
        assert_eq!(milestones_text((8, 25)), "8 of 25 story milestones");
        assert_eq!(milestones_text((25, 25)), "Story beaten");
    }

    #[test]
    fn time_left_reads_like_a_person_said_it() {
        let h = HltbTable::parse(TEXT)
            .get(Platform::Gba, "Golden Sun (USA)")
            .cloned()
            .unwrap();
        assert_eq!(time_left_text(&h, 0, None), "About 25 hours of story left");
        assert_eq!(
            time_left_text(&h, 20 * 3600, None),
            "About 3 hours of story left"
        );
        assert_eq!(
            time_left_text(&h, 22 * 3600 + 30 * 60, None),
            "About 30 minutes of story left"
        );
        assert_eq!(
            time_left_text(&h, 24 * 3600, None),
            "About 4 hours left for the extras"
        );
        assert_eq!(
            time_left_text(&h, 50 * 3600, None),
            "You've played past everything people time"
        );
    }

    #[test]
    fn the_short_line_fits_under_a_barcode() {
        let h = HltbTable::parse(TEXT)
            .get(Platform::Gba, "Golden Sun (USA)")
            .unwrap()
            .clone();
        assert_eq!(time_left_short(&h, 0, None), "25 hrs of story left");
        assert_eq!(time_left_short(&h, 20 * 3600, None), "3 hrs of story left");
        assert_eq!(
            time_left_short(&h, 22 * 3600 + 1800, None),
            "30 min of story left"
        );
        assert_eq!(
            time_left_short(&h, 24 * 3600, None),
            "4 hrs left for extras"
        );
        assert_eq!(time_left_short(&h, 50 * 3600, None), "Played past it all");
        assert_eq!(short_hours(1.0), "1 hr");
    }
}

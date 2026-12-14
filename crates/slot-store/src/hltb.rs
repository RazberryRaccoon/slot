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
}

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

/// The card's table; empty when there's no file.
pub fn read_hltb(root: &Path) -> HltbTable {
    std::fs::read_to_string(hltb_path(root))
        .map(|t| HltbTable::parse(&t))
        .unwrap_or_default()
}

/// Hours of story left, judged by the story milestones you've reached (RetroAchievements'
/// progression and win achievements) when they're known: at first mostly How Long to Beat's
/// time, then more and more your own pace (hours per milestone so far), always blended with
/// How Long to Beat's. `None` once the
/// story is done or when nothing is known about it.
pub fn story_left(h: &Hltb, played: f32, story: Option<(u32, u32)>) -> Option<f32> {
    match story {
        Some((reached, total)) if total > 0 && reached >= total => None,
        Some((reached, total)) if total > 0 && reached > 0 => {
            let f = reached as f32 / total as f32;
            let typical = h.main * (1.0 - f);
            let yours = played * (1.0 - f) / f;
            // How Long to Beat always keeps a say (a quarter at most-trusted), since milestones
            // aren't evenly spread through every game; your pace earns trust as you go.
            let w = 0.75 * (f / 0.3).min(1.0);
            Some(w * yours + (1.0 - w) * typical)
        }
        Some((_, total)) if total > 0 => Some((h.main - played).max(h.main * 0.05)),
        _ => (h.main > played).then_some(h.main - played),
    }
}

/// What's left and what of: story time (milestones first, then hours), else the extras / 100%.
fn left_and_what(h: &Hltb, played_secs: u64, story: Option<(u32, u32)>) -> (f32, Goal) {
    let played = played_secs as f32 / 3600.0;
    if let Some(left) = story_left(h, played, story) {
        return (left, Goal::Story);
    }
    let done = story.is_some_and(|(r, t)| t > 0 && r >= t);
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
    (goal - played, what)
}

#[derive(Clone, Copy, PartialEq)]
enum Goal {
    Story,
    Extras,
    All,
}

/// "About 3 hours of story left", "About 40 minutes left for the extras": a light line for
/// the in-game menu. `story` = (milestones reached, milestones in all) when known.
pub fn time_left_text(h: &Hltb, played_secs: u64, story: Option<(u32, u32)>) -> String {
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
pub fn time_left_short(h: &Hltb, played_secs: u64, story: Option<(u32, u32)>) -> String {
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
            time_left_short(&h, five, Some((8, 25))),
            "10 hrs of story left"
        );
        // slower than most: more left than hours alone would say
        assert_eq!(
            time_left_short(&h, five, Some((3, 25))),
            "20 hrs of story left"
        );
        // quicker: less
        assert_eq!(
            time_left_short(&h, five, Some((15, 25))),
            "4 hrs of story left"
        );
        // no milestones yet: How Long to Beat's time
        assert_eq!(
            time_left_short(&h, five, Some((0, 25))),
            "10 hrs of story left"
        );
        // story beaten: on to the extras, whatever the hours say
        assert_eq!(
            time_left_short(&h, five, Some((25, 25))),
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

//! "Guide": the running game's guide, where you are in it, and the pause menu's page.
//!
//! The emulator thread copies the few parts of the game's memory the guide asks about into a
//! [`Tap`] twice a second; the app works out the step from that. Nothing here writes to the
//! game, uses the network, or needs a RetroAchievements account.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use slot_gfx::TexId;
use slot_store::{Snapshot, Spot, Step, StepSince, Walkthrough};

pub const LOOK_EVERY: Duration = Duration::from_millis(500);

/// A hint is ready after twice the usual time on a step, and never before this.
const PATIENCE_SECS: f32 = 45.0 * 60.0;

pub struct Tap {
    watch: slot_store::Watch,
    latest: Mutex<(u64, Snapshot)>,
}

impl Tap {
    pub fn new(guide: &'static Walkthrough) -> Arc<Tap> {
        Arc::new(Tap {
            watch: Walkthrough::watch_all(&guide.on_this_cart()),
            latest: Mutex::new((0, Snapshot::default())),
        })
    }

    /// Copy the watched memory (on the emulator thread, between frames).
    pub fn look(&self, view: &slot_ra::MemoryView) {
        self.put(self.watch.read(|at, len| view.read(at, len)));
    }

    pub fn put(&self, seen: Snapshot) {
        // never make the game wait for the menu
        if let Ok(mut l) = self.latest.try_lock() {
            *l = (l.0 + 1, seen);
        }
    }

    fn newer(&self, than: u64) -> Option<(u64, Snapshot)> {
        let l = self.latest.lock().ok()?;
        (l.0 > than).then(|| l.clone())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Goal,
    Nudge,
    Steps,
}

pub struct WhatNow {
    /// The guide for the game you're in.
    guide: &'static Walkthrough,
    /// Every guide this cartridge has: one, or one for each game on it.
    guides: Vec<&'static Walkthrough>,
    tap: Arc<Tap>,
    root: Option<PathBuf>,
    system: &'static str,
    stem: String,
    seen: u64,
    memory: Snapshot,
    spot: Spot,
    /// A new spot, until a second look agrees: a game loading a save is half old, half new.
    maybe: Option<Spot>,
    since: Option<StepSince>,
    /// How much you've asked to see of this step, so coming back shows the same.
    level: Level,
    reported: bool,
    pub page: Option<Page>,
}

impl WhatNow {
    pub fn new(
        guide: &'static Walkthrough,
        tap: Arc<Tap>,
        root: Option<&Path>,
        system: &'static str,
        stem: &str,
    ) -> WhatNow {
        WhatNow {
            guide,
            guides: guide.on_this_cart(),
            tap,
            root: root.map(Path::to_path_buf),
            system,
            stem: stem.into(),
            seen: 0,
            memory: Snapshot::default(),
            spot: Spot::NotPlaying,
            maybe: None,
            since: root.and_then(|r| slot_store::read_guide_step(r, system, stem)),
            level: Level::Goal,
            reported: false,
            page: None,
        }
    }

    /// Follow the game: `secs` is your play time in it so far.
    pub fn tick(&mut self, secs: u64) {
        let Some((n, memory)) = self.tap.newer(self.seen) else {
            return;
        };
        self.seen = n;
        let (guide, spot) = self
            .guides
            .iter()
            .map(|g| (*g, g.spot(&memory)))
            .find(|(_, spot)| *spot != Spot::NotPlaying)
            .unwrap_or((self.guide, Spot::NotPlaying));
        self.memory = memory;
        if !std::ptr::eq(guide, self.guide) {
            // the other game on this cartridge: its steps are its own
            self.guide = guide;
            self.spot = Spot::NotPlaying;
            self.maybe = None;
        }
        if spot == self.spot {
            self.maybe = None;
            return;
        }
        if self.maybe != Some(spot) {
            self.maybe = Some(spot);
            return;
        }
        self.maybe = None;
        self.spot = spot;
        let Some(step) = self.step() else {
            return;
        };
        // the same step as last time (or before the title screen) keeps its clock
        let kept = self
            .since
            .as_ref()
            .is_some_and(|s| s.step == step.id && s.secs <= secs);
        if kept {
            return;
        }
        self.level = Level::Goal;
        self.reported = false;
        let since = StepSince {
            step: step.id.clone(),
            secs,
        };
        self.since = Some(since.clone());
        if let Some(root) = self.root.clone() {
            let (system, stem) = (self.system, self.stem.clone());
            // off the main thread: the card can take a moment, and you're playing
            let _ = std::thread::Builder::new()
                .name("slot-guide-step".into())
                .spawn(move || {
                    static ONE: Mutex<()> = Mutex::new(());
                    let _one = ONE.lock();
                    if let Err(e) = slot_store::write_guide_step(&root, system, &stem, &since) {
                        eprintln!("slot: guide: {e}");
                    }
                });
        }
    }

    pub fn step(&self) -> Option<&'static Step> {
        match self.spot {
            Spot::Step(i) => self.guide.steps.get(i),
            _ => None,
        }
    }

    /// Where the emulator puts what it sees (tests put their own there).
    #[doc(hidden)]
    pub fn tap(&self) -> &Arc<Tap> {
        &self.tap
    }

    /// You've been on this step much longer than people usually are.
    pub fn hint_ready(&self, secs: u64) -> bool {
        let (Spot::Step(i), Some(since)) = (self.spot, &self.since) else {
            return false;
        };
        let on_it = secs.saturating_sub(since.secs) as f32;
        self.level == Level::Goal && on_it > (self.guide.usual(i) * 2.0 * 3600.0).max(PATIENCE_SECS)
    }

    /// The cartridge holds several games, so what's known about its length fits none of them.
    pub fn one_of_several(&self) -> bool {
        self.guides.len() > 1
    }

    /// Share of the story behind you by the guide's own clock, for games with no known length.
    pub fn share(&self) -> f32 {
        self.guide.share(&self.memory)
    }

    pub fn open(&mut self, story: StoryLine) {
        self.page = Some(Page {
            story,
            selected: 0,
            top: 0,
            dirty: true,
            face: None,
        });
    }

    /// The level on show. Anything but a step has nothing more to ask for.
    pub fn level(&self) -> Level {
        self.level
    }

    /// The rows under the text: what A would show.
    pub fn choices(&self) -> &'static [(&'static str, Level)] {
        match (self.step(), self.level) {
            (None, _) | (_, Level::Steps) => &[],
            (_, Level::Goal) => &[
                ("Give me a nudge", Level::Nudge),
                ("Just tell me", Level::Steps),
            ],
            (_, Level::Nudge) => &[("Just tell me", Level::Steps)],
        }
    }

    /// Up or Down: between the choices, or along the steps. False at the ends.
    pub fn step_by(&mut self, down: bool, max_top: usize) -> bool {
        let (choices, level) = (self.choices().len(), self.level);
        let Some(p) = self.page.as_mut() else {
            return false;
        };
        let (at, last) = match level {
            Level::Steps => (&mut p.top, max_top),
            _ => (&mut p.selected, choices.saturating_sub(1)),
        };
        let to = match down {
            true => (*at + 1).min(last),
            false => at.saturating_sub(1),
        };
        let moved = to != *at;
        *at = to;
        p.dirty |= moved;
        moved
    }

    /// A: show the level picked.
    pub fn show(&mut self) -> bool {
        let choices = self.choices();
        let Some(p) = self.page.as_mut() else {
            return false;
        };
        let Some((_, level)) = choices.get(p.selected) else {
            return false;
        };
        self.level = *level;
        (p.selected, p.top, p.dirty) = (0, 0, true);
        true
    }

    pub fn may_report(&self) -> bool {
        self.level == Level::Steps && self.step().is_some() && !self.reported
    }

    /// Y on the steps: note on the card that this one is wrong, with what the game's memory
    /// said, so it can be fixed.
    pub fn report(&mut self, secs: u64, when: &str) -> bool {
        if !self.may_report() {
            return false;
        }
        let (Some(step), Some(root)) = (self.step(), &self.root) else {
            return false;
        };
        let line = format!(
            "{when}\t{}\t{}\tstep {}\t{} min played\t{}",
            self.system,
            self.stem,
            step.id,
            secs / 60,
            self.memory.hex()
        );
        if let Err(e) = slot_store::report_hint(root, &line) {
            eprintln!("slot: guide: {e}");
            return false;
        }
        self.reported = true;
        if let Some(p) = self.page.as_mut() {
            p.dirty = true;
        }
        true
    }

    /// The face to draw, `w` x `h`.
    pub fn draw(&self, w: u32, h: u32) -> slot_ui::UndoFace {
        let last = self
            .guide
            .last_done(&self.memory)
            .map(|s| format!("You last: {}", s.got));
        let page = self.page.as_ref();
        let story = page.map(|p| p.story.clone()).unwrap_or_default();
        let choices: Vec<&str> = self.choices().iter().map(|c| c.0).collect();
        let step = self.step();
        let body = match (step, self.level) {
            (None, _) => slot_ui::WhatNowBody::Note(match self.spot {
                Spot::Finished => &self.guide.finished,
                _ => "Load your save or start a new game, then ask me again.",
            }),
            (Some(s), Level::Goal) => slot_ui::WhatNowBody::Goal {
                goal: &s.goal,
                last: last.as_deref(),
            },
            (Some(s), Level::Nudge) => slot_ui::WhatNowBody::Nudge {
                goal: &s.goal,
                nudge: &s.nudge,
            },
            (Some(s), Level::Steps) => slot_ui::WhatNowBody::Steps {
                goal: &s.goal,
                bring: s.bring.as_deref(),
                steps: &s.route,
                top: page.map_or(0, |p| p.top),
            },
        };
        slot_ui::what_now_face(
            w,
            h,
            &slot_ui::WhatNowView {
                place: match self.reported && self.level == Level::Steps {
                    true => "Noted, thank you",
                    false => step.map_or("", |s| &s.place),
                },
                next: story.next.as_deref().filter(|_| step.is_some()),
                body,
                choices: &choices,
                selected: page.map_or(0, |p| p.selected),
                share: story.share,
                through: &story.through,
                left: &story.left,
            },
        )
    }

    /// How far the steps can scroll on a page this size.
    pub fn max_top(&self, w: u32, h: u32) -> usize {
        self.step().map_or(0, |s| {
            slot_ui::what_now_max_top(w, h, &s.goal, s.bring.as_deref(), &s.route)
        })
    }
}

/// The page's lines about the whole story, as the rest of slot estimates it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoryLine {
    /// "Next story milestone: usually about 40 min from here".
    pub next: Option<String>,
    /// 0-1.
    pub share: f32,
    pub through: String,
    pub left: String,
}

impl StoryLine {
    /// `share` of the story behind you, `left` as slot says it elsewhere, and the typical hours
    /// to the next milestone.
    pub fn new(share: f32, left: String, next: Option<f32>) -> StoryLine {
        let share = share.clamp(0.0, 1.0);
        StoryLine {
            next: next.filter(|h| *h > 0.0).map(|h| {
                format!(
                    "Next story milestone: usually about {} from here",
                    slot_store::short_hours(h)
                )
            }),
            share,
            through: match share {
                s if s >= 1.0 => "Story finished".into(),
                s => format!("{:.0}% through the story", (s * 100.0).min(99.0)),
            },
            left,
        }
    }
}

pub struct Page {
    story: StoryLine,
    selected: usize,
    top: usize,
    pub dirty: bool,
    pub face: Option<(TexId, u32, u32)>,
}

impl Page {
    /// Which level is picked and how far down its text is.
    pub fn cursor(&self) -> (usize, usize) {
        (self.selected, self.top)
    }
}

//! "Guide": where you are in a game's story, read from the game's own memory, and what to
//! do next. One plain text file per game in `crates/slot-store/guides/`, built into slot.
//!
//! A guide file, line by line (`#` starts a comment line):
//!
//! ```text
//! game BZME                 the header codes it's for (several, split by spaces; Game Boy
//!                           ones as gbc:AZLE, see `guide_key`; #1a2b3c4d for a GBA game with
//!                           a blank code, see `gba::game_code`)
//! name The Minish Cap
//! bytes save 0xAA40         "save.8" is the byte 8 (hex) past 0xAA40
//! bits  f0 0xAC9C 1         "f0.14" is bit 14 (hex) of the bits from 0xAC9C
//! bits  item 0xAB32 2       the same, two bits each
//! pointer sb1 0x5008        a 4-byte GBA pointer kept at 0x5008: the game moves what it points to
//! bits  flag sb1+0x0EE0 1   bits from 0x0EE0 past wherever sb1 points just now
//! ready main.2=2 & save.1   when there is a story to follow at all
//!
//! step grip-ring            one step of the story; "step x loose" when the order is up to you
//! place Mt. Crenel
//! done item.44              met = this step is behind you
//! here world=4              optional, loose steps only: met = this is the one you're in
//! hours 2.75                when players usually have it behind them
//! got bought the Grip Ring  "You last: ..."
//! goal / nudge / bring      the three levels of help; bring is optional
//! do Go east...             one line of the route each
//! finished You've won.      what to say once every step is done
//! ```
//!
//! Conditions: `a`, `!a`, `a=2`, `a>=3`, joined with `&` and `|` (`&` first). Addresses are
//! RetroAchievements' (GBA: 0x03000000 is 0x0000, 0x02000000 is 0x8000; Game Boy: as the
//! console sees them, 0xC000 up for its work RAM).
//!
//! Pointers: some games (Pokémon Emerald, FireRed, LeafGreen) move their save around in memory
//! every so often and keep its address in a pointer. Slot reads the pointer, then the bytes past
//! it, between frames, so never halfway through a move. A pointer that points nowhere sensible
//! reads as nothing, so the guide waits.
//!
//! Two games on one cartridge (Mother 1+2) have a guide each under the same code. Each one's
//! `ready` says which game is running, their step ids differ, and neither uses pointers.
//!
//! Where you are: the first step not done after the last one done that isn't `loose`. So a step
//! whose mark is missing (an older save, a sequence break) can't hold you back, and one you may
//! do in any order still shows up while you're among its neighbours. Among loose steps side by
//! side, one whose `here` is met goes first (the world you picked in Chain of Memories).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const FILES: &[&str] = &[
    include_str!("../guides/minish-cap.txt"),
    include_str!("../guides/link-to-the-past.txt"),
    include_str!("../guides/superstar-saga.txt"),
    include_str!("../guides/aria-of-sorrow.txt"),
    include_str!("../guides/circle-of-the-moon.txt"),
    include_str!("../guides/harmony-of-dissonance.txt"),
    include_str!("../guides/golden-sun.txt"),
    include_str!("../guides/metroid-fusion.txt"),
    include_str!("../guides/metroid-zero-mission.txt"),
    include_str!("../guides/links-awakening-dx.txt"),
    include_str!("../guides/oracle-of-ages.txt"),
    include_str!("../guides/oracle-of-seasons.txt"),
    include_str!("../guides/firered-leafgreen.txt"),
    include_str!("../guides/emerald.txt"),
    include_str!("../guides/ruby-sapphire.txt"),
    include_str!("../guides/crystalis.txt"),
    include_str!("../guides/zelda-classic-nes.txt"),
    include_str!("../guides/metroid-classic-nes.txt"),
    include_str!("../guides/zelda-ii-classic-nes.txt"),
    include_str!("../guides/golden-sun-lost-age.txt"),
    include_str!("../guides/final-fantasy-vi-advance.txt"),
    include_str!("../guides/mother-1.txt"),
    include_str!("../guides/mother-2.txt"),
    include_str!("../guides/mother-3.txt"),
    include_str!("../guides/shantae-advance.txt"),
    include_str!("../guides/sword-of-mana-hero.txt"),
    include_str!("../guides/sword-of-mana-heroine.txt"),
    include_str!("../guides/scurge-hive.txt"),
    include_str!("../guides/chain-of-memories-sora.txt"),
    include_str!("../guides/chain-of-memories-riku.txt"),
];

/// Where the bytes past pointer k are filed in a [`Snapshot`]: (k + 1) * POINTED + offset, far
/// above any real address.
const POINTED: u32 = 0x1000_0000;

/// A GBA pointer as a RetroAchievements address (0x03000000 is 0x0000, 0x02000000 is 0x8000).
fn gba_ra(ptr: u32) -> Option<u32> {
    match ptr {
        0x0200_0000..=0x0203_FFFF => Some(ptr - 0x0200_0000 + 0x8000),
        0x0300_0000..=0x0300_7FFF => Some(ptr - 0x0300_0000),
        _ => None,
    }
}

/// What to copy out of the game's memory for one guide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Watch {
    pub runs: Vec<(u32, u32)>,
    /// Where each pointer is kept (RetroAchievements addresses).
    pub pointers: Vec<u32>,
}

impl Watch {
    /// Copy it with `read(address, length)`; pointers are followed first.
    pub fn read(&self, read: impl Fn(u32, u32) -> Option<Vec<u8>>) -> Snapshot {
        let mut out = Vec::new();
        for &(at, len) in &self.runs {
            let from = match at / POINTED {
                0 => Some(at),
                k => self
                    .pointers
                    .get(k as usize - 1)
                    .and_then(|p| read(*p, 4))
                    .and_then(|b| Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?)))
                    .and_then(gba_ra)
                    .map(|base| base + at % POINTED),
            };
            if let Some(bytes) = from.and_then(|from| read(from, len)) {
                out.push((at, bytes));
            }
        }
        Snapshot(out)
    }
}

/// Bytes of the running game's memory, read together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot(pub Vec<(u32, Vec<u8>)>);

impl Snapshot {
    pub fn byte(&self, addr: u32) -> Option<u8> {
        self.0.iter().find_map(|(at, bytes)| {
            let i = addr.checked_sub(*at)? as usize;
            bytes.get(i).copied()
        })
    }

    /// One line for a report: "0aa40:00010000...".
    pub fn hex(&self) -> String {
        let runs: Vec<String> = self
            .0
            .iter()
            .map(|(at, b)| {
                let bytes: String = b.iter().map(|b| format!("{b:02x}")).collect();
                format!("{at:05x}:{bytes}")
            })
            .collect();
        runs.join(" ")
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Test {
    Set,
    Clear,
    Is(u8),
    AtLeast(u8),
}

#[derive(Clone, Debug, PartialEq)]
struct Term {
    addr: u32,
    shift: u32,
    mask: u8,
    test: Test,
}

impl Term {
    fn met(&self, m: &Snapshot) -> bool {
        let Some(byte) = m.byte(self.addr) else {
            return false;
        };
        let v = (byte >> self.shift) & self.mask;
        match self.test {
            Test::Set => v != 0,
            Test::Clear => v == 0,
            Test::Is(n) => v == n,
            Test::AtLeast(n) => v >= n,
        }
    }
}

/// Any of these, each needing all of its terms.
#[derive(Clone, Debug, Default, PartialEq)]
struct Condition(Vec<Vec<Term>>);

impl Condition {
    fn met(&self, m: &Snapshot) -> bool {
        self.0.iter().any(|all| all.iter().all(|t| t.met(m)))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Step {
    pub id: String,
    pub place: String,
    done: Condition,
    here: Condition,
    loose: bool,
    /// Hours in when players usually have this behind them.
    pub hours: f32,
    pub got: String,
    pub goal: String,
    pub nudge: String,
    pub bring: Option<String>,
    pub route: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Walkthrough {
    pub codes: Vec<String>,
    pointers: Vec<u32>,
    pub name: String,
    ready: Condition,
    pub steps: Vec<Step>,
    pub finished: String,
}

/// Where the story stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The title screen, or a file that hasn't begun.
    NotPlaying,
    Step(usize),
    Finished,
}

impl Walkthrough {
    pub fn spot(&self, m: &Snapshot) -> Spot {
        if !self.ready.met(m) {
            return Spot::NotPlaying;
        }
        let open = |i: &usize| !self.steps[*i].done.met(m);
        let Some(first) = (self.settled(m)..self.steps.len()).find(open) else {
            return Spot::Finished;
        };
        let here = (first..self.steps.len())
            .take_while(|i| self.steps[*i].loose)
            .filter(open)
            .find(|i| self.steps[*i].here.met(m));
        Spot::Step(here.unwrap_or(first))
    }

    /// How many steps are behind you for good: up to the last one done that isn't loose.
    fn settled(&self, m: &Snapshot) -> usize {
        (0..self.steps.len())
            .rev()
            .find(|i| !self.steps[*i].loose && self.steps[*i].done.met(m))
            .map_or(0, |i| i + 1)
    }

    /// The furthest step behind you.
    pub fn last_done(&self, m: &Snapshot) -> Option<&Step> {
        self.steps.iter().rev().find(|s| s.done.met(m))
    }

    pub fn find(&self, id: &str) -> Option<&Step> {
        self.steps.iter().find(|s| s.id == id)
    }

    /// Hours players usually spend on step `i`.
    pub fn usual(&self, i: usize) -> f32 {
        let before = match i {
            0 => 0.0,
            i => self.steps[i - 1].hours,
        };
        self.steps.get(i).map_or(0.0, |s| s.hours - before)
    }

    /// Share of the story behind you (0-1), by the usual hours: every step up to the last fixed
    /// one done, and the loose ones done since.
    pub fn share(&self, m: &Snapshot) -> f32 {
        let all = self.steps.last().map_or(0.0, |s| s.hours);
        match self.spot(m) {
            Spot::Finished => 1.0,
            Spot::Step(_) if all > 0.0 => {
                let settled = self.settled(m);
                let since = (settled..self.steps.len()).filter(|i| self.steps[*i].done.met(m));
                (0..settled)
                    .chain(since)
                    .map(|i| self.usual(i))
                    .sum::<f32>()
                    / all
            }
            _ => 0.0,
        }
    }

    /// The runs of memory every condition needs: (address, length).
    pub fn watches(&self) -> Vec<(u32, u32)> {
        runs_of(self.addresses().collect())
    }

    fn addresses(&self) -> impl Iterator<Item = u32> + '_ {
        std::iter::once(&self.ready)
            .chain(self.steps.iter().flat_map(|s| [&s.done, &s.here]))
            .flat_map(|c| c.0.iter().flatten().map(|t| t.addr))
    }

    /// Every guide for the same cartridge, this one included: more than one when the cartridge
    /// holds more than one game.
    pub fn on_this_cart(&'static self) -> Vec<&'static Walkthrough> {
        let others = walkthroughs()
            .iter()
            .filter(|w| !std::ptr::eq(*w, self) && w.codes.iter().any(|c| self.codes.contains(c)));
        std::iter::once(self).chain(others).collect()
    }
    /// What to copy out of the game's memory, pointers and all.
    pub fn watch(&self) -> Watch {
        Watch {
            runs: self.watches(),
            pointers: self.pointers.clone(),
        }
    }

    /// What to copy for every guide on one cartridge.
    pub fn watch_all(guides: &[&Walkthrough]) -> Watch {
        match guides {
            [one] => one.watch(),
            // pointers are numbered guide by guide, so only a lone guide may have them
            _ => Watch {
                runs: runs_of(guides.iter().flat_map(|w| w.addresses()).collect()),
                pointers: Vec::new(),
            },
        }
    }

    pub fn parse(text: &str) -> Result<Walkthrough, String> {
        let mut w = Walkthrough::default();
        let mut arrays: Vec<(String, u32, u32)> = Vec::new();
        let mut pointers: Vec<String> = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |why: &str| format!("line {}: {why}: {line}", n + 1);
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            let rest = rest.trim();
            match word {
                "game" => w.codes = rest.split_whitespace().map(String::from).collect(),
                "name" => w.name = rest.into(),
                "finished" => w.finished = rest.into(),
                "pointer" => match rest.split_once(' ') {
                    Some((name, at)) if hex(at.trim()).is_some() => {
                        pointers.push(name.into());
                        w.pointers.extend(hex(at.trim()));
                    }
                    _ => return Err(bad("not a pointer")),
                },
                "bytes" | "bits" => {
                    let p: Vec<&str> = rest.split_whitespace().collect();
                    let width = match (word, p.get(2)) {
                        ("bytes", None) => Some(8),
                        ("bits", Some(b)) => b.parse().ok().filter(|b| [1, 2, 4].contains(b)),
                        _ => None,
                    };
                    let base = p.get(1).and_then(|b| match b.split_once('+') {
                        Some((name, off)) => {
                            let k = pointers.iter().position(|p| p == name)? as u32;
                            Some((k + 1) * POINTED + hex(off).filter(|o| *o < POINTED)?)
                        }
                        None => hex(b),
                    });
                    match (p.first(), base, width) {
                        (Some(name), Some(base), Some(width)) => {
                            arrays.push((name.to_string(), base, width))
                        }
                        _ => return Err(bad("not an array")),
                    }
                }
                "ready" => w.ready = condition(rest, &arrays).map_err(|e| bad(&e))?,
                "step" => {
                    let (id, loose) = match rest.split_once(' ') {
                        Some((id, "loose")) => (id, true),
                        None if !rest.is_empty() => (rest, false),
                        _ => return Err(bad("step id?")),
                    };
                    if w.find(id).is_some() {
                        return Err(bad("there already is a step called that"));
                    }
                    w.steps.push(Step {
                        id: id.into(),
                        loose,
                        ..Step::default()
                    });
                }
                _ => {
                    let s = w.steps.last_mut().ok_or_else(|| bad("before any step"))?;
                    match word {
                        "place" => s.place = rest.into(),
                        "done" => s.done = condition(rest, &arrays).map_err(|e| bad(&e))?,
                        "here" if !s.loose => return Err(bad("only for a loose step")),
                        "here" => s.here = condition(rest, &arrays).map_err(|e| bad(&e))?,
                        "hours" => s.hours = rest.parse().map_err(|_| bad("not a number"))?,
                        "got" => s.got = rest.into(),
                        "goal" => s.goal = rest.into(),
                        "nudge" => s.nudge = rest.into(),
                        "bring" => s.bring = Some(rest.into()),
                        "do" => s.route.push(rest.into()),
                        _ => return Err(bad("unknown word")),
                    }
                }
            }
        }
        let mut hours = 0.0;
        for s in &w.steps {
            let whole = !s.done.0.is_empty()
                && !s.route.is_empty()
                && [&s.place, &s.got, &s.goal, &s.nudge]
                    .iter()
                    .all(|t| !t.is_empty());
            if !whole {
                return Err(format!("step {} is missing something", s.id));
            }
            if s.hours <= hours {
                return Err(format!("step {}: hours must go up", s.id));
            }
            hours = s.hours;
        }
        match w.codes.is_empty() || w.ready.0.is_empty() || w.steps.is_empty() {
            true => Err("no game, ready or steps".into()),
            false => Ok(w),
        }
    }
}

/// Addresses as (address, length), near ones read together.
fn runs_of(mut at: Vec<u32>) -> Vec<(u32, u32)> {
    at.sort_unstable();
    at.dedup();
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for a in at {
        match runs.last_mut() {
            Some((from, len)) if a < *from + *len + 32 => *len = a - *from + 1,
            _ => runs.push((a, 1)),
        }
    }
    runs
}

fn hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.strip_prefix("0x").unwrap_or(s), 16).ok()
}

fn condition(text: &str, arrays: &[(String, u32, u32)]) -> Result<Condition, String> {
    let any = text
        .split('|')
        .map(|all| all.split('&').map(|t| term(t.trim(), arrays)).collect())
        .collect::<Result<_, String>>()?;
    Ok(Condition(any))
}

fn term(text: &str, arrays: &[(String, u32, u32)]) -> Result<Term, String> {
    let number = |s: &str| s.parse::<u8>().map_err(|_| format!("not a number: {s}"));
    let (what, test) = if let Some(rest) = text.strip_prefix('!') {
        (rest, Test::Clear)
    } else if let Some((a, b)) = text.split_once(">=") {
        (a, Test::AtLeast(number(b)?))
    } else if let Some((a, b)) = text.split_once('=') {
        (a, Test::Is(number(b)?))
    } else {
        (text, Test::Set)
    };
    let found = what.split_once('.').and_then(|(name, i)| {
        let (_, base, width) = arrays.iter().find(|(n, ..)| n == name)?;
        let bit = hex(i)? * width;
        Some(Term {
            addr: base + bit / 8,
            shift: bit % 8,
            mask: ((1u16 << width) - 1) as u8,
            test,
        })
    });
    found.ok_or_else(|| format!("don't know {what}"))
}

/// Every guide slot comes with.
pub fn walkthroughs() -> &'static [Walkthrough] {
    static ALL: OnceLock<Vec<Walkthrough>> = OnceLock::new();
    ALL.get_or_init(|| {
        FILES
            .iter()
            .filter_map(|text| {
                Walkthrough::parse(text)
                    .map_err(|e| eprintln!("slot: guide: {e}"))
                    .ok()
            })
            .collect()
    })
}

/// What a game's guide is filed under: the code in its header, so a renamed or patched ROM still
/// has it. Game Boy games get "gbc:" in front, because codes repeat across systems: Link's
/// Awakening DX and A Link to the Past are both AZLE.
pub fn guide_key(platform: crate::Platform, code: &str) -> Option<String> {
    if code.is_empty() {
        return None;
    }
    match platform {
        crate::Platform::Gba => Some(code.to_string()),
        crate::Platform::Gb | crate::Platform::Gbc => Some(format!("gbc:{code}")),
        _ => None,
    }
}

/// The guide key read straight from a ROM's header.
pub fn rom_guide_key(platform: crate::Platform, rom: &Path) -> Option<String> {
    let code = match platform {
        crate::Platform::Gba => crate::gba::game_code(rom)?,
        crate::Platform::Gb | crate::Platform::Gbc => crate::gb::cached_header(rom)?.code,
        _ => return None,
    };
    guide_key(platform, &code)
}

/// The guide for a game, by its guide key (see [`guide_key`]); the first of them when the
/// cartridge holds several (see [`Walkthrough::on_this_cart`]).
pub fn walkthrough_for(code: &str) -> Option<&'static Walkthrough> {
    walkthroughs()
        .iter()
        .find(|w| w.codes.iter().any(|c| c == code))
}

/// Whether a game has a guide. Only the codes are read, so the shelf can ask for every cart
/// without every guide being worked through first.
pub fn has_walkthrough(code: &str) -> bool {
    static CODES: OnceLock<Vec<&'static str>> = OnceLock::new();
    CODES
        .get_or_init(|| {
            FILES
                .iter()
                .flat_map(|text| text.lines())
                .filter_map(|line| line.strip_prefix("game "))
                .flat_map(str::split_whitespace)
                .collect()
        })
        .contains(&code)
}

/// `Saves/guide_steps.txt`: the step you're on in each game and your play time when it began,
/// so slot can tell when you've been on one part a long while. One "system TAB game TAB step
/// TAB seconds" per line.
pub const GUIDE_STEPS_FILE: &str = "guide_steps.txt";
/// `Saves/guide_reports.txt`: hints you marked as wrong, with what the game's memory said.
pub const GUIDE_REPORTS_FILE: &str = "guide_reports.txt";

#[derive(Clone, Debug, PartialEq)]
pub struct StepSince {
    pub step: String,
    pub secs: u64,
}

fn saves(root: &Path, file: &str) -> PathBuf {
    root.join("Saves").join(file)
}

pub fn read_guide_step(root: &Path, system: &str, stem: &str) -> Option<StepSince> {
    let text = std::fs::read_to_string(saves(root, GUIDE_STEPS_FILE)).ok()?;
    text.lines().find_map(|l| {
        let p: Vec<&str> = l.split('\t').collect();
        match p[..] {
            [sys, s, step, secs] if sys == system && s == stem => Some(StepSince {
                step: step.into(),
                secs: secs.trim().parse().ok()?,
            }),
            _ => None,
        }
    })
}

pub fn write_guide_step(
    root: &Path,
    system: &str,
    stem: &str,
    since: &StepSince,
) -> std::io::Result<()> {
    let path = saves(root, GUIDE_STEPS_FILE);
    let key = format!("{system}\t{stem}\t");
    let mut text: String = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.starts_with(&key))
        .map(|l| format!("{l}\n"))
        .collect();
    text.push_str(&format!("{key}{}\t{}\n", since.step, since.secs));
    crate::atomic_write(&path, text.as_bytes())
}

/// Add a wrong hint to the list on the card.
pub fn report_hint(root: &Path, line: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(saves(root, GUIDE_REPORTS_FILE))?;
    writeln!(f, "{line}")?;
    f.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOVING: &str = "\
game BPEE
name Moving
pointer sb 0x5D8C
bytes fixed 0x0100
bits flag sb+0x1270 1
ready fixed.0=1
step badge
place Here
done flag.807
hours 1
got won
goal Win.
nudge Go.
do Go.
finished Done.
";

    /// Memory where the save is at `ptr` (a GBA address), with or without the badge flag.
    fn moved(ptr: u32, badge: bool) -> impl Fn(u32, u32) -> Option<Vec<u8>> {
        move |at, len| {
            let mut mem = vec![0u8; 0x48000];
            mem[0x100] = 1;
            mem[0x5D8C..0x5D90].copy_from_slice(&ptr.to_le_bytes());
            if let Some(base) = gba_ra(ptr) {
                if badge {
                    mem[(base + 0x1270 + 0x807 / 8) as usize] |= 1 << (0x807 % 8);
                }
            }
            mem.get(at as usize..(at + len) as usize)
                .map(|b| b.to_vec())
        }
    }

    #[test]
    fn a_save_that_moves_is_found_through_its_pointer() {
        let w = Walkthrough::parse(MOVING).unwrap();
        let watch = w.watch();
        assert_eq!(watch.pointers, vec![0x5D8C]);
        for ptr in [0x0202_5A00, 0x0202_5A44, 0x0202_5A7C] {
            assert_eq!(
                w.spot(&watch.read(moved(ptr, false))),
                Spot::Step(0),
                "{ptr:x}"
            );
            assert_eq!(
                w.spot(&watch.read(moved(ptr, true))),
                Spot::Finished,
                "{ptr:x}"
            );
        }
        // pointing nowhere yet (before the game sets it): nothing to read, so no step is done
        assert_eq!(w.spot(&watch.read(moved(0, true))), Spot::Step(0));
        // the fixed byte is read as it always was
        assert!(watch.read(moved(0, true)).byte(0x100) == Some(1));
    }

    #[test]
    fn a_pointer_must_be_named_before_it_is_used() {
        let late = MOVING
            .replace("pointer sb 0x5D8C\n", "")
            .replace("ready", "pointer sb 0x5D8C\nready");
        assert!(Walkthrough::parse(&late).is_err());
    }

    const SMALL: &str = "\
game AAAA
name Small
bytes s 0x10
bits f 0x20 1
bits i 0x30 2
ready s.0=2 & s.1
step a
place Here
done f.9
hours 1
got did a
goal Do a.
nudge Think a.
do Go.
step b loose
place Here
done i.5>=2 | f.3 & !f.4
hours 2
got did b
goal Do b.
nudge Think b.
do Go.
step c
place There
done f.a
hours 3
got did c
goal Do c.
nudge Think c.
do Go.
finished Done.
";

    fn small() -> Walkthrough {
        Walkthrough::parse(SMALL).unwrap()
    }

    fn mem(set: &[(u32, u8)]) -> Snapshot {
        let mut m = vec![0u8; 0x40];
        (m[0x10], m[0x11]) = (2, 1);
        for (a, b) in set {
            m[*a as usize] = *b;
        }
        Snapshot(vec![(0, m)])
    }

    #[test]
    fn the_spot_is_the_first_open_step_after_the_last_fixed_one() {
        let w = small();
        assert_eq!(w.spot(&mem(&[(0x10, 1)])), Spot::NotPlaying);
        assert_eq!(w.spot(&Snapshot::default()), Spot::NotPlaying);
        assert_eq!(w.spot(&mem(&[])), Spot::Step(0));
        // a loose step done early doesn't hide the one before it
        assert_eq!(w.spot(&mem(&[(0x31, 0x08)])), Spot::Step(0));
        assert_eq!(w.spot(&mem(&[(0x21, 2)])), Spot::Step(1));
        assert_eq!(w.spot(&mem(&[(0x21, 2), (0x31, 0x08)])), Spot::Step(2));
        assert_eq!(w.spot(&mem(&[(0x21, 2), (0x20, 0x08)])), Spot::Step(2));
        assert_eq!(w.spot(&mem(&[(0x21, 2), (0x20, 0x18)])), Spot::Step(1));
        // a missed mark can't hold you back
        assert_eq!(w.spot(&mem(&[(0x21, 4)])), Spot::Finished);
    }

    #[test]
    fn of_loose_steps_the_one_you_are_in_goes_first() {
        let step = |id: &str, loose: &str, done: &str, hours: u8| {
            format!("step {id}{loose}\nplace P\ndone {done}\nhours {hours}\ngot g\ngoal g\nnudge n\ndo d\n")
        };
        let here = |id: &str, done: &str, hours, n: u8| {
            step(id, " loose", done, hours).replace("place", &format!("here at.0={n}\nplace"))
        };
        let text = [
            "game ABCE\nname N\nbytes at 0x10\nbytes b 0x20\nready at.1=1\n".to_string(),
            step("a", "", "b.0", 1),
            here("x", "b.1", 2, 1),
            here("y", "b.2", 4, 2),
            step("z", "", "b.3", 8),
            here("w", "b.4", 10, 4),
            "finished Done.\n".into(),
        ]
        .concat();
        let w = Walkthrough::parse(&text).unwrap();
        let at = |set: &[(u32, u8)]| {
            let m = mem(set);
            (w.spot(&m), (w.share(&m) * 10.0).round())
        };
        assert_eq!(at(&[(0x10, 0), (0x20, 1)]), (Spot::Step(1), 1.0));
        assert_eq!(at(&[(0x10, 2), (0x20, 1)]), (Spot::Step(2), 1.0));
        // back in the hall, one of them done: the other one, and only the done one counts
        assert_eq!(at(&[(0x10, 0), (0x20, 1), (0x22, 1)]), (Spot::Step(1), 3.0));
        // a step that's done doesn't come back when you walk in again
        assert_eq!(at(&[(0x10, 2), (0x20, 1), (0x22, 1)]), (Spot::Step(1), 3.0));
        // nor does it reach past a fixed step, or before the first one
        assert_eq!(at(&[(0x10, 4), (0x20, 1)]), (Spot::Step(1), 1.0));
        assert_eq!(at(&[(0x10, 2)]), (Spot::Step(0), 0.0));
        let fixed = text.replace("step x loose", "step x");
        assert!(Walkthrough::parse(&fixed).unwrap_err().contains("loose"));
    }

    #[test]
    fn watches_cover_every_condition() {
        assert_eq!(small().watches(), vec![(0x10, 0x22)]);
    }

    #[test]
    fn mistakes_are_told_by_line() {
        let wrong = SMALL.replace("f.9", "g.9");
        assert!(Walkthrough::parse(&wrong).unwrap_err().contains("g.9"));
        assert!(Walkthrough::parse(&SMALL.replace("goal Do c.\n", "")).is_err());
        assert!(Walkthrough::parse(&SMALL.replace("hours 3", "hours 2")).is_err());
    }

    #[test]
    fn steps_are_remembered_per_game() {
        let dir = std::env::temp_dir().join(format!("slot-guide-steps-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Saves")).unwrap();
        let s = |step: &str, secs| StepSince {
            step: step.into(),
            secs,
        };
        write_guide_step(&dir, "GBA", "One (USA)", &s("a", 5)).unwrap();
        write_guide_step(&dir, "GBA", "Two", &s("b", 6)).unwrap();
        write_guide_step(&dir, "GBA", "One (USA)", &s("c", 7)).unwrap();
        assert_eq!(read_guide_step(&dir, "GBA", "One (USA)"), Some(s("c", 7)));
        assert_eq!(read_guide_step(&dir, "GBA", "Two"), Some(s("b", 6)));
        assert_eq!(read_guide_step(&dir, "GBA", "One"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Make `m` meet `all`, leaving everything else in it alone.
    fn satisfy(m: &mut Snapshot, all: &[Term]) {
        for t in all {
            let old = m.byte(t.addr).expect("watched");
            let v = (old >> t.shift) & t.mask;
            let v = match t.test {
                Test::Set => v.max(1),
                Test::Clear => 0,
                Test::Is(n) => n,
                Test::AtLeast(n) => v.max(n),
            };
            let new = (old & !(t.mask << t.shift)) | (v << t.shift);
            for (at, bytes) in &mut m.0 {
                if let Some(b) = t
                    .addr
                    .checked_sub(*at)
                    .and_then(|i| bytes.get_mut(i as usize))
                {
                    *b = new;
                }
            }
        }
    }

    /// Play every guide from its first step to the end, one step at a time, and by each of the
    /// ways a step can be done: every hint comes up in turn, and nothing is a dead end.
    #[test]
    fn every_guide_can_be_followed_from_start_to_finish() {
        let mut wrong = Vec::new();
        for w in walkthroughs() {
            let watched: Vec<_> = w.watches();
            let blank = Snapshot(
                watched
                    .iter()
                    .map(|(a, n)| (*a, vec![0; *n as usize]))
                    .collect(),
            );
            for (r, ready) in w.ready.0.iter().enumerate() {
                let mut m = blank.clone();
                satisfy(&mut m, ready);
                // the other ways to be ready can put steps behind you, like the credits
                if r > 0 {
                    if w.spot(&m) == Spot::NotPlaying {
                        wrong.push(format!("{} ready {r}: not playing", w.name));
                    }
                    continue;
                }
                for (i, step) in w.steps.iter().enumerate() {
                    // one that gathers up what loose steps left behind (the melodies in the
                    // Mothers) only shows when something was left
                    if step.done.0[0].len() > 3 && step.done.met(&m) {
                        continue;
                    }
                    if w.spot(&m) != Spot::Step(i) {
                        let at = match w.spot(&m) {
                            Spot::Step(n) => w.steps[n].id.clone(),
                            s => format!("{s:?}"),
                        };
                        wrong.push(format!("{} ready {r}: {} shows {at}", w.name, step.id));
                    }
                    for (k, all) in step.done.0.iter().enumerate() {
                        let mut then = m.clone();
                        satisfy(&mut then, all);
                        let on = match w.spot(&then) {
                            Spot::Step(n) => n > i,
                            s => s == Spot::Finished,
                        };
                        if !on {
                            wrong.push(format!("{}: {} by way {k} is stuck", w.name, step.id));
                        }
                    }
                    satisfy(&mut m, &step.done.0[0]);
                }
                if w.spot(&m) != Spot::Finished {
                    wrong.push(format!("{}: never finishes", w.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn the_quick_look_for_a_guide_agrees_with_the_guides() {
        for code in walkthroughs().iter().flat_map(|w| &w.codes) {
            assert!(has_walkthrough(code), "{code}");
        }
        assert!(!has_walkthrough("ZZZE") && !has_walkthrough(""));
    }
}

//! The pause menu's "What now?" page: your goal, then a nudge, then the way step by step, each
//! only when asked for. Drawn on the CPU as one picture, in the pause menu's own type; the
//! hints themselves are in ordinary upper and lower case, which reads faster.

use crate::achievements_page::Canvas;
use crate::plate::UndoFace;
use crate::power_menu::MENU_INK;
use crate::quick_menu::{quick_pointer_face, DIM_INK, GOLD, QUICK_EDGE, QUICK_LABEL_X};
use crate::text;

const FAINT: [u8; 3] = [0x6c, 0x6c, 0x76];
const STEP_PX: f32 = 19.0;
const STEP_LINE: u32 = 25;
const STEP_GAP: u32 = 8;
const STEP_INDENT: u32 = 32;

pub enum WhatNowBody<'a> {
    /// No step to help with: no save loaded, or the story's finished.
    Note(&'a str),
    Goal {
        goal: &'a str,
        last: Option<&'a str>,
    },
    Nudge {
        goal: &'a str,
        nudge: &'a str,
    },
    Steps {
        goal: &'a str,
        bring: Option<&'a str>,
        steps: &'a [String],
        /// The first step on show.
        top: usize,
    },
}

pub struct WhatNowView<'a> {
    pub place: &'a str,
    pub next: Option<&'a str>,
    pub body: WhatNowBody<'a>,
    /// The rows that show more, and the one picked.
    pub choices: &'a [&'a str],
    pub selected: usize,
    /// How far through the story, 0-1, and the words either side under the bar.
    pub share: f32,
    pub through: &'a str,
    pub left: &'a str,
}

fn edges(w: u32) -> (u32, u32) {
    (QUICK_LABEL_X as u32, w - QUICK_EDGE as u32)
}

/// `s` broken into lines no wider than `max_w`, its capitals left alone.
fn lines(s: &str, px: f32, max_w: u32) -> Vec<String> {
    let Some(font) = text::label_font() else {
        return Vec::new();
    };
    let mut out = vec![String::new()];
    for word in s.split_whitespace() {
        let line = out.last_mut().expect("never empty");
        let joined = match line.is_empty() {
            true => word.to_string(),
            false => format!("{line} {word}"),
        };
        if line.is_empty() || text::line_width(font, &joined, px, 0.0) <= max_w as f32 {
            *line = joined;
        } else {
            out.push(word.to_string());
        }
    }
    out
}

fn prose(
    c: &mut Canvas,
    (x, mut y): (u32, u32),
    s: &str,
    px: f32,
    line_h: u32,
    max_w: u32,
    ink: [u8; 3],
) -> u32 {
    let Some(font) = text::label_font() else {
        return y;
    };
    for line in lines(s, px, max_w) {
        let w = text::line_width(font, &line, px, 0.0).ceil() as u32 + 2;
        let layout = text::Layout {
            lines: vec![line],
            px,
            tracking: 0.0,
        };
        let mut face = vec![0u8; (w * line_h * 4) as usize];
        text::draw_left(&mut face, w, line_h, &layout, 1.0, ink);
        c.over(&face, w, line_h, x, y, 255);
        y += line_h;
    }
    y
}

/// Where the steps start, under the goal and what to bring.
fn steps_top(w: u32, goal: &str, bring: Option<&str>) -> u32 {
    let (left, right) = edges(w);
    let mut y = 80 + lines(goal, 15.0, right - left).len() as u32 * 20;
    if bring.is_some() {
        y += 20;
    }
    y + 10
}

fn step_height(w: u32, s: &str) -> u32 {
    let (left, right) = edges(w);
    lines(s, STEP_PX, right - left - STEP_INDENT).len() as u32 * STEP_LINE + STEP_GAP
}

/// The furthest the steps scroll: the last one whole at the bottom.
pub fn what_now_max_top(
    w: u32,
    h: u32,
    goal: &str,
    bring: Option<&str>,
    steps: &[String],
) -> usize {
    let mut room = h.saturating_sub(steps_top(w, goal, bring) + 2) + STEP_GAP;
    let mut top = steps.len();
    for s in steps.iter().rev() {
        let need = step_height(w, s);
        if need > room {
            break;
        }
        room -= need;
        top -= 1;
    }
    top.min(steps.len().saturating_sub(1))
}

/// The page as one picture `w` x `h` (the canvas above the footer).
pub fn what_now_face(w: u32, h: u32, p: &WhatNowView) -> UndoFace {
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let c = &mut Canvas {
        rgba: &mut rgba,
        w,
        h,
    };
    let (left, right) = edges(w);
    let wide = right - left;
    let heading = match p.body {
        WhatNowBody::Steps { .. } => "Step by step",
        _ => "What now?",
    };
    c.text(left, 40, 34, heading, 25.0, 20.0, 330, MENU_INK, false);
    c.text(right - 280, 40, 34, p.place, 14.0, 11.0, 280, DIM_INK, true);

    if let WhatNowBody::Steps {
        goal,
        bring,
        steps,
        top,
    } = &p.body
    {
        let mut y = prose(c, (left, 80), goal, 15.0, 20, wide, DIM_INK);
        if let Some(b) = bring {
            c.text(
                left,
                y,
                20,
                &format!("Bring: {b}"),
                13.0,
                9.0,
                wide,
                GOLD,
                false,
            );
        }
        y = steps_top(w, goal, *bring);
        let from = y;
        let mut shown = 0;
        for (i, s) in steps.iter().enumerate().skip(*top) {
            let need = step_height(w, s);
            if y + need > h + STEP_GAP {
                break;
            }
            let n = format!("{}", i + 1);
            prose(c, (left, y), &n, STEP_PX, STEP_LINE, STEP_INDENT, GOLD);
            let at = (left + STEP_INDENT, y);
            prose(c, at, s, STEP_PX, STEP_LINE, wide - STEP_INDENT, MENU_INK);
            y += need;
            shown += 1;
        }
        if shown < steps.len() {
            let max = what_now_max_top(w, h, goal, *bring, steps).max(1);
            let (x, len) = (w - 16, h - from - 12);
            c.rect(x, from, 4, len, DIM_INK, 76);
            let thumb = (len * shown as u32 / steps.len() as u32).max(16);
            let at = (len - thumb) * (*top).min(max) as u32 / max as u32;
            c.rect(x, from + at, 4, thumb, MENU_INK, 255);
        }
        return UndoFace { rgba, w, h };
    }

    if let Some(next) = p.next {
        c.text(left, 76, 22, next, 13.0, 10.0, wide, DIM_INK, false);
    }
    let mut label = |y, s: &str| {
        c.text(left, y, 22, s, 14.0, 14.0, wide, GOLD, false);
    };
    match &p.body {
        WhatNowBody::Note(note) => {
            prose(c, (left, 130), note, 24.0, 33, wide, MENU_INK);
        }
        WhatNowBody::Goal { goal, last } => {
            label(114, "Your goal");
            let y = prose(c, (left, 140), goal, 25.0, 34, wide, MENU_INK);
            if let Some(last) = last {
                prose(c, (left, y + 8), last, 16.0, 22, wide, DIM_INK);
            }
        }
        WhatNowBody::Nudge { goal, nudge } => {
            label(106, "Your goal");
            let y = prose(c, (left, 128), goal, 17.0, 23, wide, DIM_INK) + 10;
            c.text(left, y, 22, "A nudge", 14.0, 14.0, wide, GOLD, false);
            prose(c, (left, y + 24), nudge, 21.0, 28, wide, MENU_INK);
        }
        WhatNowBody::Steps { .. } => {}
    }

    // the choices sit just above the story bar
    let pointer = quick_pointer_face();
    let rows = p.choices.len() as u32;
    for (i, choice) in p.choices.iter().enumerate() {
        let y = h - 62 - (rows - i as u32) * 44;
        let lit = i == p.selected;
        if lit {
            c.rect(left - 10, y, wide + 10, 42, MENU_INK, 22);
            let py = y - 4 + 42u32.saturating_sub(pointer.h) / 2;
            let px = left - 14 - pointer.w;
            c.over(&pointer.rgba, pointer.w, pointer.h, px, py, 255);
        }
        let ink = if lit { MENU_INK } else { DIM_INK };
        c.text(left, y, 42, choice, 18.0, 18.0, wide, ink, false);
    }

    let bar = h - 46;
    c.rect(left, bar, wide, 4, FAINT, 160);
    let done = (wide as f32 * p.share.clamp(0.0, 1.0)).round() as u32;
    c.rect(left, bar, done, 4, MENU_INK, 255);
    let half = wide / 2;
    c.text(
        left,
        bar + 10,
        20,
        p.through,
        13.0,
        10.0,
        half,
        DIM_INK,
        false,
    );
    c.text(
        left + half,
        bar + 10,
        20,
        p.left,
        13.0,
        10.0,
        half,
        DIM_INK,
        true,
    );
    UndoFace { rgba, w, h }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_keep_their_case_and_fit() {
        let font = text::label_font().unwrap();
        let got = lines("Go north from Mt. Crenel and bomb the wall", 20.0, 200);
        assert!(got.len() > 1);
        assert!(got
            .iter()
            .all(|l| text::line_width(font, l, 20.0, 0.0) <= 200.0));
        assert_eq!(got.join(" "), "Go north from Mt. Crenel and bomb the wall");
    }

    #[test]
    fn short_routes_dont_scroll_and_long_ones_reach_their_end() {
        let steps = |n: usize| vec!["Go through the door to the north.".to_string(); n];
        assert_eq!(what_now_max_top(720, 421, "Goal.", None, &steps(4)), 0);
        let top = what_now_max_top(720, 421, "Goal.", None, &steps(30));
        assert!(top > 15 && top < 29, "{top}");
    }

    /// Every hint of every guide, on the handheld's own screen: nothing runs into the rows below
    /// it, gets cut off, or can't be scrolled to.
    #[test]
    fn every_hint_of_every_guide_fits_the_page() {
        let (w, h) = (720, 421);
        let (left, right) = edges(w);
        let wide = right - left;
        let font = text::label_font().unwrap();
        let rows = |s: &str, px, line, max| lines(s, px, max).len() as u32 * line;
        let small = |s: &str, px, max: u32| {
            text::line_width(font, &s.to_uppercase(), px, 0.0) <= max as f32
        };
        let mut wrong = Vec::new();
        for g in slot_store::walkthroughs() {
            if 130 + rows(&g.finished, 24.0, 33, wide) > h - 62 {
                wrong.push(format!("{}: the ending is too long", g.name));
            }
            let mut got = String::new();
            for s in &g.steps {
                let mut bad = |why: &str| wrong.push(format!("{} / {}: {why}", g.name, s.id));
                let goal = 140 + rows(&s.goal, 25.0, 34, wide) + 8 + rows(&got, 16.0, 22, wide);
                if goal > h - 62 - 2 * 44 {
                    bad(&format!("goal ends at {goal}"));
                }
                let nudge =
                    128 + rows(&s.goal, 17.0, 23, wide) + 34 + rows(&s.nudge, 21.0, 28, wide);
                if nudge > h - 62 - 44 {
                    bad(&format!("nudge ends at {nudge}"));
                }
                let bring = s.bring.as_deref();
                if bring.is_some_and(|b| !small(&format!("Bring: {b}"), 9.0, wide)) {
                    bad("what to bring is cut off");
                }
                if !small(&s.place, 11.0, 280) {
                    bad("the place is cut off");
                }
                let top = what_now_max_top(w, h, &s.goal, bring, &s.route);
                let last: u32 = s.route[top..].iter().map(|r| step_height(w, r)).sum();
                if steps_top(w, &s.goal, bring) + last > h + STEP_GAP {
                    bad("the last step can't be reached");
                }
                got = format!("You last: {}", s.got);
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

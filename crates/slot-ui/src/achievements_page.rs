//! The in-game menu's Achievements page: a game's RetroAchievements with their badges, what each
//! asks of you, and how many players have earned it. Drawn on the CPU as one picture for the
//! rows in view (redrawn when the cursor moves), in the pause menu's own type and inks.

use crate::plate::UndoFace;
use crate::power_menu::MENU_INK;
use crate::quick_menu::{quick_pointer_face, DIM_INK, QUICK_EDGE, QUICK_LABEL_X};
use crate::text;

/// Where the rows start, below the header (without / with the timeline).
pub const ACH_TOP: u32 = 108;
pub const ACH_TOP_TRAIL: u32 = 180;
/// One achievement's height.
pub const ACH_ROW_H: u32 = 60;
const BADGE: u32 = 50;
const TEXT_X: u32 = QUICK_LABEL_X as u32 + BADGE + 16;
const RIGHT_W: u32 = 96;
const FAINT: [u8; 3] = [0x6c, 0x6c, 0x76];
const GOLD: [u8; 3] = [0xf0, 0xc4, 0x4c];

/// One row as the page shows it.
pub struct AchRowView<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub points: u32,
    pub unlocked: bool,
    /// Share of players who have it, 0-100.
    pub rarity: f32,
    /// A locked story milestone kept secret until you peek (Y) or earn it.
    pub hidden: bool,
    /// 0-100 for achievements that count something ("collect 50 coins"), when started.
    pub measured: f32,
    /// "Story", "Finale", "Missable": a small tag after the title.
    pub tag: Option<&'a str>,
    /// The badge, RGBA (any size; drawn at 50 px). `None` until it's been downloaded.
    pub badge: Option<(&'a [u8], u32, u32)>,
}

pub struct AchPageView<'a> {
    pub game: &'a str,
    pub unlocked: u32,
    pub total: u32,
    pub points: u32,
    pub points_total: u32,
    /// The lines under the heading: RetroAchievements' own play-time stats, when known.
    pub stats: &'a [String],
    /// The story / extras / 100% timeline with you on it, when the game's length is known.
    pub trail: Option<AchTrail>,
    pub rows: &'a [AchRowView<'a>],
    pub selected: usize,
    /// The first row in view.
    pub top: usize,
}

/// The play report's timeline, in hours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AchTrail {
    pub main: f32,
    pub plus: Option<f32>,
    pub all: Option<f32>,
    pub played: f32,
    /// Where you stand on it: your story milestones when known, else your hours.
    pub along: f32,
}

pub fn ach_top(trail: bool) -> u32 {
    match trail {
        true => ACH_TOP_TRAIL,
        false => ACH_TOP,
    }
}

/// How many rows fit above the footer on a canvas this tall.
pub fn ach_rows_in_view(h: u32, trail: bool) -> usize {
    (h.saturating_sub(ach_top(trail)) / ACH_ROW_H).max(1) as usize
}

/// The page as one picture `w` x `h` (the canvas above the footer).
pub fn achievements_face(w: u32, h: u32, p: &AchPageView) -> UndoFace {
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let mut c = Canvas {
        rgba: &mut rgba,
        w,
        h,
    };
    let left = QUICK_LABEL_X as u32;
    let right = w - QUICK_EDGE as u32;

    // heading: "8 of 25" big, points to the right, a thin bar, the stats below
    let head = format!("{} of {} achievements", p.unlocked, p.total);
    c.text(
        left,
        40,
        34,
        &head,
        24.0,
        20.0,
        right - left - 170,
        MENU_INK,
        false,
    );
    let pts = format!("{} of {} points", p.points, p.points_total);
    c.text(right - 170, 40, 34, &pts, 15.0, 12.0, 170, DIM_INK, true);
    let mut y = 80;
    if let Some(t) = p.trail {
        trail(&mut c, left as f32, right as f32, &t);
        y = 140;
    } else {
        let frac = match p.total {
            0 => 0.0,
            t => p.unlocked as f32 / t as f32,
        };
        c.rect(left, 78, right - left, 3, FAINT, 160);
        let done = ((right - left) as f32 * frac).round() as u32;
        c.rect(left, 78, done, 3, MENU_INK, 255);
        y += 4;
    }
    for (i, line) in p.stats.iter().take(2).enumerate() {
        let ink = if i == 0 { MENU_INK } else { DIM_INK };
        let line_y = y + i as u32 * 18;
        c.text(left, line_y, 20, line, 13.0, 11.0, right - left, ink, false);
    }

    let top_y = ach_top(p.trail.is_some());
    let in_view = ach_rows_in_view(h, p.trail.is_some());
    let pointer = quick_pointer_face();
    for (slot, (i, row)) in p
        .rows
        .iter()
        .enumerate()
        .skip(p.top)
        .take(in_view)
        .enumerate()
    {
        let y = top_y + slot as u32 * ACH_ROW_H;
        let lit = i == p.selected;
        if lit {
            c.rect(
                left - 10,
                y + 2,
                right - left + 14,
                ACH_ROW_H - 4,
                MENU_INK,
                22,
            );
            let (pw, ph) = (pointer.w, pointer.h);
            let py = y + (ACH_ROW_H.saturating_sub(ph)) / 2;
            c.over(&pointer.rgba, pw, ph, left - 14 - pw, py, 255);
        }
        // the badge: in colour once earned, grey and dim until then, hidden ones barely there
        let by = y + (ACH_ROW_H - BADGE) / 2;
        match row.badge {
            Some((src, sw, sh)) => {
                let mut b = scale(src, sw, sh, BADGE);
                if !row.unlocked {
                    grey(&mut b, if row.hidden { 0.16 } else { 0.5 });
                }
                c.over(&b, BADGE, BADGE, left, by, 255);
            }
            None => c.rect(left, by, BADGE, BADGE, FAINT, 90),
        }
        if row.hidden {
            c.text(left, by, BADGE, "?", 26.0, 26.0, BADGE, DIM_INK, true);
        }
        if row.measured > 0.0 && !row.unlocked {
            let f = (row.measured / 100.0).clamp(0.0, 1.0);
            c.rect(left, by + BADGE + 3, BADGE, 3, FAINT, 200);
            c.rect(
                left,
                by + BADGE + 3,
                (BADGE as f32 * f).round() as u32,
                3,
                MENU_INK,
                255,
            );
        }

        let text_w = right - RIGHT_W - TEXT_X;
        let ink = match (row.unlocked, lit) {
            (true, _) | (false, true) => MENU_INK,
            (false, false) => DIM_INK,
        };
        let (title, description) = match (row.hidden, lit) {
            (false, _) => (row.title, row.description),
            (true, true) => ("Hidden story milestone", "Press Y to peek at it"),
            (true, false) => ("Hidden story milestone", "Keep playing to reveal it"),
        };
        let mut title_end = TEXT_X;
        if let Some(end) = c.text(TEXT_X, y + 6, 24, title, 18.0, 13.0, text_w, ink, false) {
            title_end = end;
        }
        if let Some(tag) = row.tag.filter(|_| !row.hidden) {
            let colour = match row.unlocked {
                true => GOLD,
                false => FAINT,
            };
            if title_end + 60 < TEXT_X + text_w {
                c.text(
                    title_end + 10,
                    y + 9,
                    18,
                    tag,
                    11.0,
                    11.0,
                    90,
                    colour,
                    false,
                );
            }
        }
        let desc_ink = match row.unlocked || lit {
            true => DIM_INK,
            false => FAINT,
        };
        c.paragraph(TEXT_X, y + 30, text_w, description, 12.0, 2, desc_ink);

        // how rare it is, and its points
        let pct = match row.rarity {
            r if r <= 0.0 => "-".to_string(),
            r if r < 10.0 => format!("{r:.1}%"),
            r => format!("{r:.0}%"),
        };
        c.text(
            right - RIGHT_W,
            y + 8,
            24,
            &pct,
            18.0,
            14.0,
            RIGHT_W,
            ink,
            true,
        );
        let pts = match row.points {
            1 => "1 point".to_string(),
            n => format!("{n} points"),
        };
        c.text(
            right - RIGHT_W,
            y + 32,
            18,
            &pts,
            11.0,
            11.0,
            RIGHT_W,
            FAINT,
            true,
        );
    }

    // scroll bar, as in the menu
    if p.rows.len() > in_view {
        let (x, top, len) = (w - 16, top_y + 4, in_view as u32 * ACH_ROW_H - 8);
        c.rect(x, top, 4, len, DIM_INK, 76);
        let thumb = (len as f32 * in_view as f32 / p.rows.len() as f32).max(16.0) as u32;
        let room = len - thumb;
        let at = room as f32 * p.top as f32 / (p.rows.len() - in_view) as f32;
        c.rect(x, top + at.round() as u32, 4, thumb, MENU_INK, 255);
    }
    if p.rows.is_empty() {
        c.text(
            left,
            top_y + 40,
            30,
            p.game,
            16.0,
            12.0,
            right - left,
            DIM_INK,
            false,
        );
    }
    UndoFace { rgba, w, h }
}

fn hours(h: f32) -> String {
    match h {
        h if h < 1.0 => format!("{}m", ((h * 60.0 / 5.0).round() as u32 * 5).max(5)),
        h if h < 10.0 => format!("{}h", (h * 2.0).round() / 2.0),
        h => format!("{}h", h.round() as u32),
    }
}

/// The receipt's trail, light on dark: a line to the furthest flag, flags at Story / + Extras /
/// 100% (filled once passed), the part you've walked, and a "You 5h" tag over where you are.
fn trail(c: &mut Canvas, x0: f32, x1: f32, t: &AchTrail) {
    let (x0, x1) = (x0 + 6.0, x1 - 16.0);
    let goal = [Some(t.main), t.plus, t.all]
        .into_iter()
        .flatten()
        .fold(0.0f32, f32::max);
    let span = goal.max(t.along).max(t.played) * 1.04;
    let pos = |h: f32| x0 + (x1 - x0) * (h / span).clamp(0.0, 1.0);
    let base = 116.0;
    c.rect(x0 as u32, base as u32 - 1, (x1 - x0) as u32, 2, FAINT, 255);
    let walked = pos(t.along);
    c.rect(
        x0 as u32,
        base as u32 - 2,
        (walked - x0) as u32,
        4,
        MENU_INK,
        255,
    );
    c.disc(x0, base, 4.0, MENU_INK, 0.0);
    let mut flags = vec![("Story", t.main)];
    if let Some(plus) = t.plus.filter(|v| *v > t.main * 1.04) {
        flags.push(("+ Extras", plus));
    }
    let before = flags.iter().map(|f| f.1).fold(0.0f32, f32::max);
    if let Some(all) = t.all.filter(|v| *v > before * 1.04) {
        flags.push(("100%", all));
    }
    let mut last_end = 0u32;
    for (name, v) in flags {
        let fx = pos(v);
        let passed = t.along >= v - 0.001;
        let ink = if passed { MENU_INK } else { DIM_INK };
        c.rect(fx as u32, base as u32 - 20, 1, 20, ink, 255);
        c.tri(fx + 1.0, base - 20.0, 13.0, 10.0, ink);
        match passed {
            true => c.disc(fx, base, 4.0, MENU_INK, 0.0),
            false => c.disc(fx, base, 4.5, DIM_INK, 2.5),
        }
        let label = format!("{name} {}", hours(v));
        let lw = text::label_font().map_or(90, |f| {
            text::line_width(f, &label.to_uppercase(), 11.0, text::tracking_for(11.0)) as u32 + 4
        });
        let lx = (fx as u32)
            .saturating_sub(lw / 2)
            .max(last_end)
            .min(x1 as u32 + 16 - lw);
        if let Some(end) = c.text(lx, base as u32 + 6, 16, &label, 11.0, 9.0, lw, ink, false) {
            last_end = end + 4;
        }
    }
    // you
    if t.played >= 0.02 {
        c.disc(walked, base, 6.5, MENU_INK, 0.0);
        c.disc(walked, base, 2.5, [0x20, 0x20, 0x26], 0.0);
        let tag = format!("You {}", hours(t.played));
        let Some(font) = text::label_font() else {
            return;
        };
        let px = 11.0;
        let tw =
            text::line_width(font, &tag.to_uppercase(), px, text::tracking_for(px)) as u32 + 14;
        let bx = (walked as u32)
            .saturating_sub(tw / 2)
            .min((x1 as u32 + 16).saturating_sub(tw))
            .max((x0 as u32).saturating_sub(6));
        let top = base as u32 - 44;
        c.rect(bx, top, tw, 17, MENU_INK, 255);
        c.tri_down(walked, top as f32 + 17.0, 5.0, 5.0, MENU_INK);
        c.text(bx + 7, top, 17, &tag, px, px, tw, [0x18, 0x18, 0x1e], false);
    }
}

pub(crate) struct Canvas<'a> {
    pub rgba: &'a mut [u8],
    pub w: u32,
    pub h: u32,
}

impl Canvas<'_> {
    /// A disc (or a ring `width` thick when width > 0), anti-aliased.
    fn disc(&mut self, cx: f32, cy: f32, r: f32, ink: [u8; 3], width: f32) {
        let (x0, y0) = (
            (cx - r - 1.0).max(0.0) as u32,
            (cy - r - 1.0).max(0.0) as u32,
        );
        for y in y0..(cy + r + 2.0) as u32 {
            for x in x0..(cx + r + 2.0) as u32 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let outer = (r + 0.5 - d).clamp(0.0, 1.0);
                let inner = match width > 0.0 {
                    true => (d - (r - width) + 0.5).clamp(0.0, 1.0),
                    false => 1.0,
                };
                let a = (outer * inner * 255.0) as u8;
                if a > 0 {
                    self.rect(x, y, 1, 1, ink, a);
                }
            }
        }
    }

    /// A pennant pointing right from (x, y): `w` long, `h` tall.
    fn tri(&mut self, x: f32, y: f32, w: f32, h: f32, ink: [u8; 3]) {
        for row in 0..h as u32 {
            let t = (row as f32 + 0.5) / h;
            let len = w * (1.0 - (2.0 * t - 1.0).abs());
            self.rect(x as u32, y as u32 + row, len.round() as u32, 1, ink, 255);
        }
    }

    /// A small arrow pointing down, its top edge centred on (cx, y).
    fn tri_down(&mut self, cx: f32, y: f32, half: f32, h: f32, ink: [u8; 3]) {
        for row in 0..h as u32 {
            let hw = half * (1.0 - row as f32 / h);
            let x = (cx - hw).round().max(0.0) as u32;
            self.rect(x, y as u32 + row, (2.0 * hw).round() as u32, 1, ink, 255);
        }
    }

    pub fn rect(&mut self, x: u32, y: u32, w: u32, h: u32, ink: [u8; 3], a: u8) {
        for yy in y..(y + h).min(self.h) {
            for xx in x..(x + w).min(self.w) {
                let at = ((yy * self.w + xx) * 4) as usize;
                over_px(&mut self.rgba[at..at + 4], [ink[0], ink[1], ink[2], a]);
            }
        }
    }

    /// Lay RGBA `src` over the page at (x, y), `alpha` times its own.
    pub fn over(&mut self, src: &[u8], sw: u32, sh: u32, x: u32, y: u32, alpha: u8) {
        for yy in 0..sh {
            for xx in 0..sw {
                let (dx, dy) = (x + xx, y + yy);
                if dx >= self.w || dy >= self.h {
                    continue;
                }
                let s = ((yy * sw + xx) * 4) as usize;
                let a = (src[s + 3] as u32 * alpha as u32 / 255) as u8;
                let at = ((dy * self.w + dx) * 4) as usize;
                over_px(
                    &mut self.rgba[at..at + 4],
                    [src[s], src[s + 1], src[s + 2], a],
                );
            }
        }
    }

    /// One line in the menu's type, fitted between `max_px` and `min_px`, cut with "..." if
    /// still too long. Returns where it ends.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        x: u32,
        y: u32,
        box_h: u32,
        s: &str,
        max_px: f32,
        min_px: f32,
        max_w: u32,
        ink: [u8; 3],
        right: bool,
    ) -> Option<u32> {
        let font = text::label_font()?;
        let mut layout = text::fit(font, s, max_w as f32, 1, max_px, min_px);
        let full = s.to_uppercase();
        let mut line = layout.lines.first()?.clone();
        if line.split_whitespace().count() < full.split_whitespace().count()
            || line.len() < full.len()
        {
            line = cut(font, &full, layout.px, layout.tracking, max_w as f32);
        }
        let lw = text::line_width(font, &line, layout.px, layout.tracking).ceil() as u32 + 2;
        layout.lines = vec![line];
        let mut face = vec![0u8; (lw * box_h * 4) as usize];
        text::draw_left(&mut face, lw, box_h, &layout, 1.0, ink);
        let at = match right {
            true => (x + max_w).saturating_sub(lw),
            false => x,
        };
        self.over(&face, lw, box_h, at, y, 255);
        Some(at + lw)
    }

    /// Wrapped small text, at most `lines` lines, the last cut with "..." if needed.
    #[allow(clippy::too_many_arguments)]
    fn paragraph(
        &mut self,
        x: u32,
        y: u32,
        max_w: u32,
        s: &str,
        px: f32,
        lines: usize,
        ink: [u8; 3],
    ) {
        let Some(font) = text::label_font() else {
            return;
        };
        let tracking = text::tracking_for(px);
        let mut out: Vec<String> = Vec::new();
        let mut line = String::new();
        let words: Vec<String> = s
            .to_uppercase()
            .split_whitespace()
            .map(String::from)
            .collect();
        let mut used = 0;
        for word in &words {
            let joined = match line.is_empty() {
                true => word.clone(),
                false => format!("{line} {word}"),
            };
            if line.is_empty() || text::line_width(font, &joined, px, tracking) <= max_w as f32 {
                line = joined;
                used += 1;
                continue;
            }
            out.push(std::mem::take(&mut line));
            if out.len() == lines {
                break;
            }
            line = word.clone();
            used += 1;
        }
        if out.len() < lines && !line.is_empty() {
            out.push(line);
        }
        if used < words.len() {
            if let Some(last) = out.last_mut() {
                let rest = format!("{last} {}", words[used..].join(" "));
                *last = cut(font, &rest, px, tracking, max_w as f32);
            }
        }
        let line_h = 16;
        for (i, l) in out.iter().enumerate() {
            let layout = text::Layout {
                lines: vec![l.clone()],
                px,
                tracking,
            };
            let lw = text::line_width(font, l, px, tracking).ceil() as u32 + 2;
            let mut face = vec![0u8; (lw * line_h * 4) as usize];
            text::draw_left(&mut face, lw, line_h, &layout, 1.0, ink);
            self.over(&face, lw, line_h, x, y + i as u32 * line_h, 255);
        }
    }
}

/// `s` cut to fit `max_w` with "..." on the end.
fn cut(font: &fontdue::Font, s: &str, px: f32, tracking: f32, max_w: f32) -> String {
    if text::line_width(font, s, px, tracking) <= max_w {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>().trim_end().to_string() + "...";
        if text::line_width(font, &t, px, tracking) <= max_w {
            return t;
        }
    }
    String::new()
}

fn over_px(dst: &mut [u8], src: [u8; 4]) {
    let a = src[3] as u32;
    if a == 0 {
        return;
    }
    let under = dst[3] as u32 * (255 - a) / 255;
    let out = a + under;
    for c in 0..3 {
        dst[c] = ((src[c] as u32 * a + dst[c] as u32 * under + out / 2) / out) as u8;
    }
    dst[3] = out as u8;
}

/// Box-filtered resize to a `size` square.
fn scale(src: &[u8], sw: u32, sh: u32, size: u32) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        let (y0, y1) = (y * sh / size, ((y + 1) * sh / size).max(y * sh / size + 1));
        for x in 0..size {
            let (x0, x1) = (x * sw / size, ((x + 1) * sw / size).max(x * sw / size + 1));
            let mut sum = [0u32; 4];
            let mut n = 0;
            for yy in y0..y1.min(sh) {
                for xx in x0..x1.min(sw) {
                    let s = ((yy * sw + xx) * 4) as usize;
                    let a = src[s + 3] as u32;
                    for c in 0..3 {
                        sum[c] += src[s + c] as u32 * a;
                    }
                    sum[3] += a;
                    n += 1;
                }
            }
            let at = ((y * size + x) * 4) as usize;
            for c in 0..3 {
                out[at + c] = sum[c].checked_div(sum[3]).unwrap_or(0) as u8;
            }
            out[at + 3] = (sum[3] / n.max(1)) as u8;
        }
    }
    out
}

/// Greyscale at `level` brightness, the way RetroAchievements shows badges you haven't earned.
fn grey(rgba: &mut [u8], level: f32) {
    for px in rgba.chunks_exact_mut(4) {
        let l = 0.3 * px[0] as f32 + 0.59 * px[1] as f32 + 0.11 * px[2] as f32;
        let v = (l * level).round().clamp(0.0, 255.0) as u8;
        px[0] = v;
        px[1] = v;
        px[2] = v;
    }
}

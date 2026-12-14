//! The play report: a long Game Boy Printer receipt about one game (who made it, how long
//! you've played, the How Long to Beat trail with its flags, play by month). Printed from the
//! back of a cart.

use fontdue::Font;

use crate::plate::UndoFace;
use crate::receipt::print_sheet;
use crate::text;

const PW: usize = 226;
const L: f32 = 14.0;
const R: f32 = 212.0;
const C: f32 = PW as f32 / 2.0;

/// Everything the receipt says, already worded (the app knows dates and time zones).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayReport {
    pub title: String,
    pub system: String,
    /// Developer, publisher, released, genre: (label, value), only the ones known.
    pub details: Vec<(String, String)>,
    /// "5h 01m".
    pub total: String,
    /// On this slot, before slot, sessions, started, last played.
    pub rows: Vec<(String, String)>,
    pub trail: Option<ReportTrail>,
    /// The last few months, oldest first: ("Dec", seconds on this slot).
    pub months: Vec<(String, u64)>,
    /// Under the bars: "December 1m".
    pub month_note: Option<String>,
    /// "Printed Dec 13, 2026 22:49".
    pub printed: Option<String>,
    /// RetroAchievements, when the game has a set.
    pub achievements: Option<ReportAchievements>,
}

/// The receipt's achievement checklist.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReportAchievements {
    /// "12 of 35 earned".
    pub summary: String,
    /// "60 of 175 points".
    pub points: String,
    /// Earned of all, for the bar.
    pub got: u32,
    pub all: u32,
    /// The story milestones in the game's order: (title, reached).
    pub story: Vec<(String, bool)>,
    /// Other unlocks, newest first.
    pub earned: Vec<String>,
    /// "And 3 more earned", "23 more to find".
    pub notes: Vec<String>,
}

/// How Long to Beat, as the trail draws it. Hours.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReportTrail {
    pub main: f32,
    pub plus: Option<f32>,
    pub all: Option<f32>,
    pub played: f32,
    /// "A few weeks of evenings".
    pub mood: String,
    /// "10 hrs of story left".
    pub left: String,
    /// "About a third of the way" ("" for none).
    pub progress: String,
    /// Story milestones from RetroAchievements: (reached, total). When known, "you" stands on
    /// the trail where your milestones put you instead of guessing from hours.
    pub story: Option<(u32, u32)>,
}

/// Ink coverage for one tone, the paper's width and growing as things are drawn.
struct Layer {
    cov: Vec<f32>,
}

impl Layer {
    fn new() -> Layer {
        Layer { cov: Vec::new() }
    }

    fn ensure(&mut self, rows: usize) {
        if self.cov.len() < rows * PW {
            self.cov.resize(rows * PW, 0.0);
        }
    }

    fn add(&mut self, x: i32, y: i32, v: f32) {
        if x < 0 || y < 0 || x >= PW as i32 || v <= 0.0 {
            return;
        }
        self.ensure(y as usize + 1);
        let at = y as usize * PW + x as usize;
        self.cov[at] = self.cov[at].max(v.min(1.0));
    }

    /// Cover every pixel by how much of it lies inside, testing 4×4 points per pixel.
    fn fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, inside: impl Fn(f32, f32) -> bool) {
        for py in y0.floor() as i32..y1.ceil() as i32 {
            for px in x0.floor() as i32..x1.ceil() as i32 {
                let mut n = 0;
                for sy in 0..4 {
                    for sx in 0..4 {
                        let (fx, fy) = (
                            px as f32 + (sx as f32 + 0.5) / 4.0,
                            py as f32 + (sy as f32 + 0.5) / 4.0,
                        );
                        n += inside(fx, fy) as u32;
                    }
                }
                self.add(px, py, n as f32 / 16.0);
            }
        }
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.fill(x0, y0, x1, y1, |x, y| {
            x >= x0 && x < x1 && y >= y0 && y < y1
        });
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32) {
        self.fill(cx - r, cy - r, cx + r, cy + r, |x, y| {
            (x - cx).hypot(y - cy) <= r
        });
    }

    fn ring(&mut self, cx: f32, cy: f32, r: f32, w: f32) {
        self.fill(cx - r, cy - r, cx + r, cy + r, |x, y| {
            let d = (x - cx).hypot(y - cy);
            d <= r && d >= r - w
        });
    }

    fn tri(&mut self, p: [(f32, f32); 3]) {
        let (x0, x1) = (
            p.iter().map(|q| q.0).fold(f32::MAX, f32::min),
            p.iter().map(|q| q.0).fold(f32::MIN, f32::max),
        );
        let (y0, y1) = (
            p.iter().map(|q| q.1).fold(f32::MAX, f32::min),
            p.iter().map(|q| q.1).fold(f32::MIN, f32::max),
        );
        let side = |a: (f32, f32), b: (f32, f32), x: f32, y: f32| {
            (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)
        };
        self.fill(x0, y0, x1, y1, |x, y| {
            let (a, b, c) = (
                side(p[0], p[1], x, y),
                side(p[1], p[2], x, y),
                side(p[2], p[0], x, y),
            );
            (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0)
        });
    }

    /// A line of text with `top` as its cap top; x is its left, right or centre by `align`.
    fn text(
        &mut self,
        font: &Font,
        line: &str,
        px: f32,
        track: f32,
        (x, top): (f32, f32),
        align: Align,
    ) {
        let tracking = track * px;
        let w = text::line_width(font, line, px, tracking);
        let mut pen = match align {
            Align::Left => x,
            Align::Right => x - w,
            Align::Centre => x - w / 2.0,
        };
        let Some(vm) = font.horizontal_line_metrics(px) else {
            return;
        };
        let cap = font.metrics('H', px).height as f32;
        let base = top + cap;
        let _ = vm;
        for ch in line.chars() {
            let (m, cov) = font.rasterize(ch, px);
            let gx = (pen + m.xmin as f32).round() as i32;
            let gy = (base - (m.height as f32 + m.ymin as f32)).round() as i32;
            for r in 0..m.height {
                for c in 0..m.width {
                    self.add(
                        gx + c as i32,
                        gy + r as i32,
                        cov[r * m.width + c] as f32 / 255.0,
                    );
                }
            }
            pen += m.advance_width + tracking;
        }
    }

    /// Thermal printing: half the ink from the smooth shapes, half from a blocky half-resolution
    /// pass, like the pairing slip's type.
    fn thermal(&self, rows: usize, blocky: bool) -> Vec<f32> {
        let mut out = vec![0.0f32; PW * rows];
        let at = |x: usize, y: usize| self.cov.get(y * PW + x).copied().unwrap_or(0.0);
        let smooth = if blocky { 0.5 } else { 1.0 };
        for y in 0..rows {
            for x in 0..PW {
                out[y * PW + x] = at(x, y) * smooth;
            }
        }
        if !blocky {
            return out;
        }
        for ly in 0..rows / 2 {
            for lx in 0..PW / 2 {
                let (x, y) = (lx * 2, ly * 2);
                let v = (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0;
                if v > 90.0 / 255.0 {
                    for (oy, ox) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                        out[(y + oy) * PW + x + ox] += 0.5;
                    }
                }
            }
        }
        out
    }
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Right,
    Centre,
}

struct Pen<'a> {
    font: &'a Font,
    dark: Layer,
    faint: Layer,
    /// Paper-coloured marks over dark ink (the "You" tag's words).
    knock: Layer,
    y: f32,
    /// Text size and spacing multiplier.
    k: f32,
}

fn width(font: &Font, line: &str, px: f32, track: f32) -> f32 {
    text::line_width(font, line, px, track * px)
}

/// The largest size up to `px` (not below `min`) at which `line` fits `max_w`.
fn fit(font: &Font, line: &str, px: f32, min: f32, track: f32, max_w: f32) -> f32 {
    let mut px = px;
    while px > min && width(font, line, px, track) > max_w {
        px -= 0.5;
    }
    px
}

/// Break `line` into lines no wider than `max_w`, at most `max` of them (the last one shrinks).
fn wrap(font: &Font, line: &str, px: f32, track: f32, max_w: f32, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in line.split_whitespace() {
        let next = match cur.is_empty() {
            true => word.to_string(),
            false => format!("{cur} {word}"),
        };
        if width(font, &next, px, track) <= max_w || cur.is_empty() || out.len() + 1 >= max {
            cur = next;
        } else {
            out.push(std::mem::replace(&mut cur, word.to_string()));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl Pen<'_> {
    /// Bigger text spaces its letters tighter so lines still fit the paper.
    fn tight(&self) -> f32 {
        1.0 / (1.0 + 3.0 * (self.k - 1.0).max(0.0))
    }

    fn centred(&mut self, line: &str, px: f32, track: f32, faint: bool, gap: f32) {
        let (px, gap, track) = (px * self.k, gap * self.k, track * self.tight());
        let line = line.to_uppercase();
        let px = fit(self.font, &line, px, px * 0.7, track, R - L);
        let layer = if faint {
            &mut self.faint
        } else {
            &mut self.dark
        };
        layer.text(self.font, &line, px, track, (C, self.y), Align::Centre);
        self.y += gap;
    }

    fn rule(&mut self, before: f32, after: f32) {
        let (before, after) = (before * self.k, after * self.k);
        self.y += before;
        let mut x = L;
        while x < R {
            self.dark.rect(x, self.y, (x + 3.0).min(R), self.y + 1.0);
            x += 7.0;
        }
        self.y += after;
    }

    /// "LABEL ........ VALUE"; a value too long to sit beside its label drops to its own line.
    fn row(&mut self, label: &str, value: &str) {
        let tr = 0.08 * self.tight();
        let px_row = 12.0 * self.k;
        let (label, value) = (label.to_uppercase(), value.to_uppercase());
        let lw = width(self.font, &label, px_row, tr);
        self.dark
            .text(self.font, &label, px_row, tr, (L, self.y), Align::Left);
        let room = R - L - lw - 12.0;
        if width(self.font, &value, px_row, tr) > room {
            self.y += 17.0 * self.k;
            let px = fit(self.font, &value, px_row, 8.0, tr, R - L);
            self.dark
                .text(self.font, &value, px, tr, (R, self.y), Align::Right);
        } else {
            self.dark
                .text(self.font, &value, px_row, tr, (R, self.y), Align::Right);
        }
        self.y += 20.0 * self.k;
    }
}

/// A tick box: an outline, ticked when `got`.
fn tick_box(p: &mut Pen, x: f32, top: f32, got: bool) {
    let s = 9.0 * p.k;
    let layer = if got { &mut p.dark } else { &mut p.faint };
    layer.rect(x, top, x + s, top + 1.0);
    layer.rect(x, top + s - 1.0, x + s, top + s);
    layer.rect(x, top, x + 1.0, top + s);
    layer.rect(x + s - 1.0, top, x + s, top + s);
    if got {
        let k = p.k;
        // a check: down-right then up-right, 1.6 px thick
        let seg = |px: f32, py: f32, (ax, ay): (f32, f32), (bx, by): (f32, f32)| {
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (px - ax - t * dx).hypot(py - ay - t * dy) <= 0.8 * k
        };
        let a = (x + 0.22 * s, top + 0.52 * s);
        let b = (x + 0.42 * s, top + 0.74 * s);
        let c = (x + 0.80 * s, top + 0.24 * s);
        p.dark.fill(x, top, x + s, top + s, |px, py| {
            seg(px, py, a, b) || seg(px, py, b, c)
        });
    }
}

/// One checklist line: box, then the title (up to two lines).
fn tick_line(p: &mut Pen, title: &str, got: bool) {
    let px = 10.0 * p.k;
    let tr = 0.06 * p.tight();
    let indent = 15.0 * p.k;
    let title = title.to_uppercase();
    let lines = wrap(p.font, &title, px, tr, R - L - indent, 2);
    tick_box(p, L, p.y + 1.0 * p.k, got);
    for line in lines {
        let px = fit(p.font, &line, px, px * 0.75, tr, R - L - indent);
        let layer = if got { &mut p.dark } else { &mut p.faint };
        layer.text(p.font, &line, px, tr, (L + indent, p.y), Align::Left);
        p.y += 13.0 * p.k;
    }
    p.y += 3.0 * p.k;
}

fn achievements(p: &mut Pen, a: &ReportAchievements) {
    p.centred("Achievements", 12.0, 0.15, false, 20.0);
    p.centred(&a.summary, 16.0, 0.05, false, 22.0);
    if !a.points.is_empty() {
        p.centred(&a.points, 10.0, 0.12, true, 18.0);
    }
    // the bar: earned of all, like the trail's walked line
    let (x0, x1) = (L + 6.0, R - 6.0);
    let base = p.y + 2.0;
    p.faint.rect(x0, base - 1.0, x1, base + 1.0);
    let done = x0 + (x1 - x0) * a.got as f32 / a.all.max(1) as f32;
    p.dark.rect(x0, base - 2.0, done, base + 2.0);
    p.y += 16.0 * p.k;
    if !a.story.is_empty() {
        p.centred("Story milestones", 10.0, 0.15, true, 18.0);
        for (title, got) in &a.story {
            tick_line(p, title, *got);
        }
        p.y += 6.0 * p.k;
    }
    if !a.earned.is_empty() {
        p.centred("Also earned", 10.0, 0.15, true, 18.0);
        for title in &a.earned {
            tick_line(p, title, true);
        }
    }
    if !a.notes.is_empty() {
        p.y += 4.0 * p.k;
        for note in &a.notes {
            p.centred(note, 10.0, 0.1, true, 16.0);
        }
    }
    p.y += 6.0 * p.k;
}

fn hours(h: f32) -> String {
    match h {
        h if h < 1.0 => format!("{}M", ((h * 60.0 / 5.0).round() as u32 * 5).max(5)),
        h if h < 10.0 => format!("{}H", (h * 2.0).round() / 2.0),
        h => format!("{}H", h.round() as u32),
    }
}

fn trail(p: &mut Pen, t: &ReportTrail) {
    let (x0, x1) = (L + 6.0, R - 10.0);
    let goal = [Some(t.main), t.plus, t.all]
        .into_iter()
        .flatten()
        .fold(0.0f32, f32::max);
    let span = goal.max(t.played) * 1.06;
    let pos = |h: f32| x0 + (x1 - x0) * (h / span).clamp(0.0, 1.0);
    let base = p.y + 22.0;
    // how far along the story you are: your milestones if known, else your hours
    let along = match t.story {
        // story done: the extras and 100% flags still go by hours
        Some((reached, total)) if total > 0 && reached >= total => t.played.max(t.main),
        Some((reached, total)) if total > 0 => t.main * reached as f32 / total as f32,
        _ => t.played,
    };
    // the trail, and the part walked so far
    p.faint.rect(x0, base - 1.0, x1, base + 1.0);
    let walked = pos(along);
    p.dark.rect(x0, base - 2.0, walked, base + 2.0);
    p.dark.disc(x0, base, 4.0);
    let mut flags = vec![("STORY", t.main)];
    if let Some(plus) = t.plus.filter(|v| *v > t.main * 1.04) {
        flags.push(("+ EXTRAS", plus));
    }
    let before = flags.iter().map(|f| f.1).fold(0.0f32, f32::max);
    if let Some(all) = t.all.filter(|v| *v > before * 1.04) {
        flags.push(("100%", all));
    }
    let mut last_x = [f32::MIN; 2];
    for (name, v) in flags {
        let fx = pos(v);
        p.dark.rect(fx - 0.5, base - 24.0, fx + 0.5, base);
        p.dark.tri([
            (fx + 1.0, base - 24.0),
            (fx + 13.0, base - 19.0),
            (fx + 1.0, base - 14.0),
        ]);
        match along >= v - 0.001 {
            true => p.dark.disc(fx, base, 4.0),
            false => p.dark.ring(fx, base, 4.5, 2.0),
        }
        let cx = fx.clamp(L + 22.0, R - 22.0);
        let row = usize::from(cx - last_x[0] < 48.0 * p.k);
        let row = if row == 1 && cx - last_x[1] < 48.0 * p.k {
            0
        } else {
            row
        };
        last_x[row] = cx;
        let k = p.k;
        let ly = base + 12.0 * k + row as f32 * 26.0 * k;
        if row == 1 {
            p.faint.rect(fx - 0.5, base + 6.0, fx + 0.5, ly - 2.0);
        }
        p.faint
            .text(p.font, name, 9.0 * k, 0.1, (cx, ly), Align::Centre);
        p.dark.text(
            p.font,
            &hours(v),
            11.0 * k,
            0.05,
            (cx, ly + 11.0 * k),
            Align::Centre,
        );
    }
    // where you are
    if t.played >= 0.05 {
        p.dark.disc(walked, base, 6.0);
        p.knock.disc(walked, base, 3.0);
        let tag = format!("YOU {}", hours(t.played));
        let k = p.k;
        let tw = width(p.font, &tag, 10.0 * k, 0.08);
        let bx = (walked - tw / 2.0 - 6.0).clamp(L - 4.0, R + 4.0 - tw - 12.0);
        p.dark
            .rect(bx, base - 22.0 - 16.0 * k, bx + tw + 12.0, base - 22.0);
        p.dark.tri([
            (walked - 4.0, base - 22.5),
            (walked + 4.0, base - 22.5),
            (walked, base - 17.0),
        ]);
        p.knock.text(
            p.font,
            &tag,
            10.0 * k,
            0.08,
            (bx + 6.0, base - 22.0 - 12.0 * k),
            Align::Left,
        );
    }
    p.y = base + 66.0 * p.k;
}

fn months(p: &mut Pen, months: &[(String, u64)]) {
    let n = months.len().max(1) as f32;
    let bw = (R - L) / n;
    let (top, bh) = (p.y, 46.0);
    let most = months.iter().map(|m| m.1).max().unwrap_or(0).max(1) as f32;
    for (i, (name, secs)) in months.iter().enumerate() {
        let bx = L + i as f32 * bw + 6.0;
        let w = bw - 12.0;
        match *secs {
            0 => p.faint.rect(bx, top + bh - 2.0, bx + w, top + bh),
            s => p.dark.rect(
                bx,
                top + bh - (bh * s as f32 / most).max(3.0),
                bx + w,
                top + bh,
            ),
        }
        p.faint.text(
            p.font,
            &name.to_uppercase(),
            9.0 * p.k,
            0.05,
            (bx + w / 2.0, top + bh + 6.0),
            Align::Centre,
        );
    }
    p.y = top + bh + 6.0 + 22.0 * p.k;
}

/// How the ink is laid down.
#[derive(Clone, Copy, Debug)]
struct ReportInk {
    /// Half the ink from a blocky half-resolution pass, like the pairing slip (blurs small text).
    blocky: bool,
    /// How dark the grey lines print (0..1).
    faint: f32,
    /// Text size (and spacing) against the first version's.
    scale: f32,
}

/// Sharp ink, grey lines dark enough to read, text 10% bigger than the first version: on the
/// handheld's screen the blocky thermal look and smaller type blurred together.
const INK: ReportInk = ReportInk {
    blocky: false,
    faint: 0.72,
    scale: 1.1,
};

/// Lay the report out and print it on thermal paper.
pub fn play_report_face(report: &PlayReport) -> UndoFace {
    play_report_face_with(report, INK)
}

fn play_report_face_with(report: &PlayReport, ink: ReportInk) -> UndoFace {
    let Some(font) = text::label_font() else {
        return print_sheet(&vec![0.0; PW * 425], &vec![0.0; PW * 425], 425);
    };
    let mut p = Pen {
        font,
        dark: Layer::new(),
        faint: Layer::new(),
        knock: Layer::new(),
        y: 30.0,
        k: ink.scale,
    };
    p.centred("Play report", 10.0, 0.25, true, 20.0);
    let title = report.title.to_uppercase();
    let title_track = 0.06 / (1.0 + 3.0 * (ink.scale - 1.0).max(0.0));
    for line in wrap(font, &title, 14.5 * ink.scale, title_track, R - L, 3) {
        p.centred(&line, 14.5, 0.06, false, 19.0);
    }
    p.y += ink.scale;
    p.centred(&report.system, 10.0, 0.2, true, 24.0);
    if !report.details.is_empty() {
        p.rule(0.0, 14.0);
        for (k, v) in &report.details {
            p.row(k, v);
        }
        p.y += 4.0 * ink.scale;
    }
    p.rule(0.0, 16.0);
    p.centred(&report.total, 34.0, 0.05, false, 44.0);
    p.centred("Played in all", 10.0, 0.2, true, 24.0);
    for (k, v) in &report.rows {
        p.row(k, v);
    }
    if let Some(t) = &report.trail {
        p.rule(4.0, 16.0);
        p.centred("How long to beat", 12.0, 0.15, false, 20.0);
        p.centred(&t.mood, 10.0, 0.12, true, 40.0);
        trail(&mut p, t);
        p.centred(&t.left, 12.0, 0.1, false, 18.0);
        if !t.progress.is_empty() {
            p.centred(&t.progress, 10.0, 0.1, true, 18.0);
        }
        p.y += 6.0 * ink.scale;
    }
    if let Some(a) = &report.achievements {
        p.rule(0.0, 16.0);
        achievements(&mut p, a);
    }
    if report.months.iter().any(|m| m.1 > 0) {
        p.rule(0.0, 16.0);
        p.centred("On this slot, by month", 12.0, 0.12, false, 24.0);
        months(&mut p, &report.months);
        if let Some(note) = &report.month_note {
            p.centred(note, 10.0, 0.1, true, 24.0);
        }
    }
    if let Some(printed) = &report.printed {
        p.rule(0.0, 14.0);
        p.centred(printed, 9.0, 0.1, true, 26.0);
    }
    let rows = ((p.y + 12.0).ceil() as usize).max(425);
    let rows = rows + rows % 2;
    let dark = p.dark.thermal(rows, ink.blocky);
    let faint = p.faint.thermal(rows, ink.blocky);
    let knock = p.knock.thermal(rows, ink.blocky);
    let typed: Vec<f32> = (0..PW * rows)
        .map(|i| (dark[i].max(faint[i] * ink.faint) * (1.0 - knock[i]).max(0.0)).clamp(0.0, 1.0))
        .collect();
    print_sheet(&vec![0.0; PW * rows], &typed, rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn minish() -> PlayReport {
        PlayReport {
            title: "The Legend of Zelda: The Minish Cap".into(),
            system: "Game Boy Advance".into(),
            details: vec![
                ("Developer".into(), "Flagship".into()),
                ("Publisher".into(), "Nintendo".into()),
                ("Released".into(), "Nov 2004".into()),
                ("Genre".into(), "Action-adventure".into()),
            ],
            total: "5h 01m".into(),
            rows: vec![("Sessions".into(), "1".into())],
            trail: Some(ReportTrail {
                main: 15.5,
                plus: Some(19.2),
                all: Some(25.0),
                played: 5.0,
                mood: "A few weeks of evenings".into(),
                left: "10 hrs of story left".into(),
                progress: "About a third of the way".into(),
                story: None,
            }),
            months: vec![("Nov".into(), 0), ("Dec".into(), 60)],
            month_note: Some("December 1m".into()),
            printed: Some("Printed Dec 13, 2026 22:49".into()),
            achievements: None,
        }
    }

    #[test]
    fn the_checklist_lengthens_the_receipt_with_ticks_and_faint_boxes() {
        let plain = play_report_face(&minish());
        let mut r = minish();
        r.achievements = Some(ReportAchievements {
            summary: "3 of 5 earned".into(),
            points: "15 of 40 points".into(),
            got: 3,
            all: 5,
            story: vec![
                ("A New Quest".into(), true),
                ("Blade Upgrade".into(), false),
            ],
            earned: vec!["Bovine Locksmith".into(), "Hyrule Book Club I".into()],
            notes: vec!["1 more to find".into()],
        });
        let listed = play_report_face(&r);
        assert_eq!(listed.w, plain.w);
        assert!(listed.h > plain.h + 100, "{} vs {}", listed.h, plain.h);
    }

    #[test]
    fn a_full_report_runs_longer_than_the_pairing_slip() {
        if text::label_font().is_none() {
            return;
        }
        let face = play_report_face(&minish());
        assert_eq!(face.w, PW as u32);
        assert!(face.h > 600, "{}", face.h);
        assert_eq!(face.h % 2, 0);
        assert_eq!(face.rgba.len(), (face.w * face.h * 4) as usize);
    }

    #[test]
    fn a_bare_report_is_still_a_whole_slip() {
        let face = play_report_face(&PlayReport {
            title: "Tetris".into(),
            total: "Under a minute".into(),
            ..PlayReport::default()
        });
        assert!(face.h >= 425);
    }

    #[test]
    fn half_hours_print_as_halves() {
        assert_eq!(hours(2.5), "2.5H");
        assert_eq!(hours(3.0), "3H");
        assert_eq!(hours(0.4), "25M");
        assert_eq!(hours(15.5), "16H");
    }
}

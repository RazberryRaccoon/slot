//! The back of a cart, for turning it over on the shelf: the cart's own shell (its colour and
//! finish, with the board showing through a clear one) seen from behind, with a printed
//! "play record" sticker where the label would be, and the plastic side the turn shows.

// Pixel loops index several channel arrays at once; plain index loops read clearest.
#![allow(clippy::needless_range_loop)]

use slot_store::Cart;

use crate::cart::{bare_face, cart_backing, cart_interior, gb_shell_of, is_clear, label_box};
use crate::text::{self, Layout};
use crate::CartFace;

/// Backs are painted at twice the shelf size: the turned cart is held up larger.
pub const BACK_SCALE: u32 = 2;

const PAPER: [u8; 3] = [243, 237, 224];
const INK: [u8; 3] = [44, 40, 36];
const FAINT: [u8; 3] = [138, 128, 116];
const ACCENT: [u8; 3] = [196, 62, 54];
const TRACK: [u8; 3] = [210, 200, 186];

/// The story / extras / 100% times and how far the player is, in hours.
#[derive(Clone, Debug, PartialEq)]
pub struct Ruler {
    pub main: f32,
    pub plus: Option<f32>,
    pub all: Option<f32>,
    pub played: f32,
}

/// What the sticker says. Lines left empty are left off.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BackInfo {
    pub title: String,
    /// "6h 10m played", "Not played yet".
    pub played: String,
    /// "12 sessions · since Dec 13, 2026".
    pub detail: String,
    /// "About 17 hours of story left".
    pub note: String,
    pub ruler: Option<Ruler>,
    /// Unlocked of all.
    pub achievements: Option<(u32, u32)>,
}

/// The shell from behind with the sticker on, at `BACK_SCALE` times the face size.
pub fn back_face(cart: &Cart, info: &BackInfo) -> CartFace {
    let gba = gb_shell_of(cart).is_none();
    let front = solid(cart, bare_face(cart));
    let mut shell = mirrored(&front);
    logo_reads_right(&mut shell, &front, gba);
    let mut back = upscale(&shell, BACK_SCALE);
    let (lx, ly, lw, lh) = label_box(cart);
    let k = BACK_SCALE;
    let x = (shell.w - lx - lw) * k;
    sticker(&mut back, (x, ly * k, lw * k, lh * k), info);
    back
}

/// A clear cart's face with its board and coloured back plastic behind it, so it reads as a
/// solid object when it's lifted off the shelf. Other carts come back as they are.
pub fn solid_front(cart: &Cart, face: CartFace) -> CartFace {
    solid(cart, face)
}

/// The cart's side: a strip of its plastic, `w` wide and `BACK_SCALE` times its height, with
/// the seam where the two halves meet and light falling off round the edges. `inset` is how
/// many face pixels of see-through margin the shell art has at each side.
pub fn back_edge(cart: &Cart, w: u32, inset: u32) -> CartFace {
    let face = solid(cart, bare_face(cart));
    let h = face.h * BACK_SCALE;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let cols = (inset + 2).min(face.w - 1)..(inset + 8).min(face.w);
    for y in 0..h {
        let sy = (y / BACK_SCALE).min(face.h - 1);
        let mut sum = [0u32; 4];
        let mut n = 0;
        for sx in cols.clone() {
            let i = ((sy * face.w + sx) * 4) as usize;
            for c in 0..4 {
                sum[c] += u32::from(face.rgba[i + c]);
            }
            n += 1;
        }
        let px = sum.map(|v| (v / n.max(1)) as f32);
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            // Rounded plastic: brightest just past the middle, darker toward both faces.
            let mut light = 0.62 + 0.38 * (std::f32::consts::PI * (0.12 + 0.76 * u)).sin();
            if (0.46..0.54).contains(&u) {
                light *= 0.55;
            } else if (0.54..0.58).contains(&u) {
                light *= 1.08;
            }
            let i = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                rgba[i + c] = (px[c] * light).clamp(0.0, 255.0) as u8;
            }
            rgba[i + 3] = px[3] as u8;
        }
    }
    CartFace { rgba, w, h }
}

/// The logo sits near the middle of the cart, so the back can wear it the right way round:
/// copy the lettering across from the front, unflipped, into the mirrored strip or plate.
fn logo_reads_right(back: &mut CartFace, front: &CartFace, gba: bool) {
    let w = front.w;
    let ((x0, x1), (y0, y1)) = match gba {
        true => ((80u32, 274u32), (24u32, 46u32)),
        false => ((54, 258), (44, 70)),
    };
    for y in y0..y1.min(front.h) {
        for x in x0..x1 {
            let s = ((y * w + x) * 4) as usize;
            let d = ((y * w + (w - x1) + (x - x0)) * 4) as usize;
            back.rgba[d..d + 4].copy_from_slice(&front.rgba[s..s + 4]);
        }
    }
}

fn solid(cart: &Cart, face: CartFace) -> CartFace {
    if !is_clear(cart) {
        return face;
    }
    let mut out = cart_backing(gb_shell_of(cart));
    let interior = cart_interior(cart);
    if (out.w, out.h) != (face.w, face.h) || (interior.w, interior.h) != (face.w, face.h) {
        return face;
    }
    over(&mut out.rgba, &interior.rgba);
    over(&mut out.rgba, &face.rgba);
    out
}

fn over(dst: &mut [u8], src: &[u8]) {
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let sa = f32::from(s[3]) / 255.0;
        let da = f32::from(d[3]) / 255.0;
        let oa = sa + da * (1.0 - sa);
        if oa <= 0.0 {
            continue;
        }
        for c in 0..3 {
            let v = (f32::from(s[c]) * sa + f32::from(d[c]) * da * (1.0 - sa)) / oa;
            d[c] = v.round().clamp(0.0, 255.0) as u8;
        }
        d[3] = (oa * 255.0).round() as u8;
    }
}

fn mirrored(face: &CartFace) -> CartFace {
    let mut rgba = vec![0u8; face.rgba.len()];
    for y in 0..face.h {
        for x in 0..face.w {
            let s = ((y * face.w + x) * 4) as usize;
            let d = ((y * face.w + face.w - 1 - x) * 4) as usize;
            rgba[d..d + 4].copy_from_slice(&face.rgba[s..s + 4]);
        }
    }
    CartFace {
        rgba,
        w: face.w,
        h: face.h,
    }
}

/// Bilinear, with colour weighted by alpha so the see-through margin doesn't darken the edge.
fn upscale(face: &CartFace, k: u32) -> CartFace {
    let (w, h) = (face.w * k, face.h * k);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let at = |x: i64, y: i64| -> [f32; 4] {
        let x = x.clamp(0, i64::from(face.w) - 1) as u32;
        let y = y.clamp(0, i64::from(face.h) - 1) as u32;
        let i = ((y * face.w + x) * 4) as usize;
        let a = f32::from(face.rgba[i + 3]);
        [
            f32::from(face.rgba[i]) * a,
            f32::from(face.rgba[i + 1]) * a,
            f32::from(face.rgba[i + 2]) * a,
            a,
        ]
    };
    for y in 0..h {
        let fy = (y as f32 + 0.5) / k as f32 - 0.5;
        let (y0, ty) = (fy.floor() as i64, fy - fy.floor());
        for x in 0..w {
            let fx = (x as f32 + 0.5) / k as f32 - 0.5;
            let (x0, tx) = (fx.floor() as i64, fx - fx.floor());
            let (a, b, c, d) = (
                at(x0, y0),
                at(x0 + 1, y0),
                at(x0, y0 + 1),
                at(x0 + 1, y0 + 1),
            );
            let mut p = [0f32; 4];
            for i in 0..4 {
                let top = a[i] + (b[i] - a[i]) * tx;
                let bot = c[i] + (d[i] - c[i]) * tx;
                p[i] = top + (bot - top) * ty;
            }
            let o = ((y * w + x) * 4) as usize;
            if p[3] > 0.0 {
                for i in 0..3 {
                    rgba[o + i] = (p[i] / p[3]).round().clamp(0.0, 255.0) as u8;
                }
            }
            rgba[o + 3] = p[3].round().clamp(0.0, 255.0) as u8;
        }
    }
    CartFace { rgba, w, h }
}

fn paint(dst: &mut CartFace, x: f32, y: f32, w: f32, h: f32, colour: [u8; 3], alpha: f32) {
    let (x0, y0) = (x.max(0.0) as u32, y.max(0.0) as u32);
    let x1 = ((x + w).ceil() as u32).min(dst.w);
    let y1 = ((y + h).ceil() as u32).min(dst.h);
    for py in y0..y1 {
        for px in x0..x1 {
            // Partial cover at the rectangle's edges keeps thin lines smooth.
            let cx = ((px as f32 + 1.0).min(x + w) - (px as f32).max(x)).clamp(0.0, 1.0);
            let cy = ((py as f32 + 1.0).min(y + h) - (py as f32).max(y)).clamp(0.0, 1.0);
            let a = alpha * cx * cy;
            let i = ((py * dst.w + px) * 4) as usize;
            for c in 0..3 {
                let d = f32::from(dst.rgba[i + c]);
                dst.rgba[i + c] = (d + (f32::from(colour[c]) - d) * a).round() as u8;
            }
        }
    }
}

/// Text in a box: left, centred or right along its width, centred on its height.
#[derive(Copy, Clone, PartialEq)]
enum Align {
    Left,
    Centre,
    Right,
}

#[allow(clippy::too_many_arguments)]
fn words(
    dst: &mut CartFace,
    text: &str,
    (x, y, w, h): (u32, u32, u32, u32),
    px: f32,
    min_px: f32,
    colour: [u8; 3],
    align: Align,
) {
    let Some(font) = text::label_font() else {
        return;
    };
    if text.is_empty() || w == 0 || h == 0 {
        return;
    }
    let mut px = px;
    let tracking = |px: f32| (px * 0.02).round();
    while px > min_px && text::line_width(font, text, px, tracking(px)) > w as f32 {
        px -= 1.0;
    }
    let mut line = text.to_string();
    let mut keep: Vec<char> = text.chars().collect();
    while keep.len() > 1 && text::line_width(font, &line, px, tracking(px)) > w as f32 {
        keep.pop();
        let kept: String = keep.iter().collect();
        line = format!("{}…", kept.trim_end());
    }
    let width = text::line_width(font, &line, px, tracking(px));
    let pen = match align {
        Align::Left => 0.0,
        Align::Centre => (w as f32 - width) / 2.0,
        Align::Right => w as f32 - width,
    };
    let layout = Layout {
        lines: vec![line],
        px,
        tracking: tracking(px),
    };
    let cov = text::coverage_left(w, h, &layout, pen.max(0.0));
    for (i, a) in cov.into_iter().enumerate() {
        if a == 0 {
            continue;
        }
        let (cx, cy) = (x + i as u32 % w, y + i as u32 / w);
        if cx >= dst.w || cy >= dst.h {
            continue;
        }
        let o = ((cy * dst.w + cx) * 4) as usize;
        let a = f32::from(a) / 255.0;
        for c in 0..3 {
            let d = f32::from(dst.rgba[o + c]);
            dst.rgba[o + c] = (d + (f32::from(colour[c]) - d) * a).round() as u8;
        }
    }
}

fn sticker(dst: &mut CartFace, (x, y, w, h): (u32, u32, u32, u32), info: &BackInfo) {
    // The paper sits a little inside the recess, with a soft shadow under its lower edge.
    let m = (w.min(h) as f32 * 0.035).round() as u32;
    let (x, y, w, h) = (x + m, y + m, w - 2 * m, h - 2 * m);
    let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
    for i in 1..=4 {
        let s = i as f32;
        paint(dst, fx + s * 0.5, fy + s, fw, fh, [0, 0, 0], 0.07);
    }
    paint(dst, fx, fy, fw, fh, PAPER, 1.0);
    // A little tooth in the paper.
    let mut seed = 0x9e37_79b9u32 ^ (w * 31 + h);
    for py in y..y + h {
        for px in x..x + w {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let n = (seed % 9) as i32 - 4;
            let o = ((py * dst.w + px) * 4) as usize;
            for c in 0..3 {
                dst.rgba[o + c] = (i32::from(dst.rgba[o + c]) + n).clamp(0, 255) as u8;
            }
        }
    }

    // Sizes follow the sticker's width; a tall Game Boy label spreads its lines out more.
    let u = fw / 100.0;
    let pad = (5.5 * u).round() as u32;
    let band = (fh * 0.15).max(9.0 * u).round() as u32;
    paint(dst, fx, fy, fw, band as f32, ACCENT, 1.0);
    let small = band as f32 * 0.58;
    words(
        dst,
        "PLAY RECORD",
        (x + pad, y, w - 2 * pad, band),
        small,
        small * 0.6,
        PAPER,
        Align::Left,
    );
    if let Some((got, all)) = info.achievements {
        words(
            dst,
            &format!("{got} / {all}"),
            (x + pad, y, w - 2 * pad, band),
            small,
            small * 0.6,
            PAPER,
            Align::Right,
        );
    }

    let body_top = y + band;
    let body_h = h - band;
    let line_w = w - 2 * pad;
    // A title too long for one line gets two on a tall (Game Boy) sticker.
    let two = (h as f32 > w as f32 * 0.7)
        .then(|| title_split(&info.title, line_w as f32, body_h as f32 / 7.0))
        .flatten();
    let mut rows = 1.3 + 0.95 + 0.85 + 0.3;
    if two.is_some() {
        rows += 0.95;
    }
    if info.ruler.is_some() {
        rows += 2.1;
    }
    if !info.detail.is_empty() {
        rows += 0.8;
    }
    let row = (body_h as f32 / rows).min(12.5 * u);
    let gap = (body_h as f32 - row * rows) / 2.0;
    let mut cy = body_top as f32 + gap + row * 0.12;

    let title_lines = match &two {
        Some((a, b)) => vec![a.clone(), b.clone()],
        None => vec![info.title.clone()],
    };
    for (i, t) in title_lines.iter().enumerate() {
        words(
            dst,
            t,
            (x + pad, cy as u32, line_w, (row * 1.2) as u32),
            row * 0.95,
            row * if two.is_some() { 0.6 } else { 0.55 },
            INK,
            Align::Left,
        );
        cy += row * if i + 1 < title_lines.len() { 0.95 } else { 1.3 };
    }

    if let Some(r) = &info.ruler {
        ruler(dst, r, (x + pad, cy as u32, line_w, (row * 1.9) as u32));
        cy += row * 2.1;
    }

    words(
        dst,
        &info.played,
        (x + pad, cy as u32, line_w, row as u32),
        row * 0.8,
        row * 0.5,
        INK,
        Align::Left,
    );
    cy += row * 0.95;
    words(
        dst,
        &info.note,
        (x + pad, cy as u32, line_w, row as u32),
        row * 0.62,
        row * 0.45,
        INK,
        Align::Left,
    );
    cy += row * 0.85;
    words(
        dst,
        &info.detail,
        (x + pad, cy as u32, line_w, row as u32),
        row * 0.55,
        row * 0.4,
        FAINT,
        Align::Left,
    );
}

/// Two lines for a title that won't fit on one at a comfortable size: split at the word break
/// that leaves the longer line shortest (after a colon when there is one).
fn title_split(title: &str, max_w: f32, px: f32) -> Option<(String, String)> {
    let font = text::label_font()?;
    let track = (px * 0.02).round();
    if text::line_width(font, title, px * 0.95, track) <= max_w {
        return None;
    }
    if let Some((a, b)) = title.split_once(": ") {
        return Some((format!("{a}:"), b.to_string()));
    }
    let words: Vec<&str> = title.split_whitespace().collect();
    (1..words.len())
        .map(|i| (words[..i].join(" "), words[i..].join(" ")))
        .min_by(|(a, b), (c, d)| {
            let wide = |s: &str| text::line_width(font, s, px, track);
            wide(a)
                .max(wide(b))
                .partial_cmp(&wide(c).max(wide(d)))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// The track from the start to 100%, ticks at the story and extras, and the player's mark.
fn ruler(dst: &mut CartFace, r: &Ruler, (x, y, w, h): (u32, u32, u32, u32)) {
    let end = r.all.or(r.plus).unwrap_or(r.main).max(r.main) * 1.04;
    let (fx, fw) = (x as f32, w as f32 - 2.0);
    let at = |hours: f32| fx + fw * (hours / end).clamp(0.0, 1.0);
    let line_y = y as f32 + h as f32 * 0.42;
    let thick = (h as f32 * 0.07).max(2.0);
    let tag_h = (h as f32 * 0.3) as u32;
    let label_y = (line_y + thick * 2.0) as u32;
    paint(dst, fx, line_y, fw, thick, TRACK, 1.0);
    paint(dst, fx, line_y, at(r.played) - fx, thick, ACCENT, 1.0);
    let ticks = [
        Some((r.main, "Story")),
        r.plus.map(|p| (p, "+Extras")),
        r.all.map(|a| (a, "100%")),
    ];
    let mut last_right = 0f32;
    for (hours, name) in ticks.into_iter().flatten() {
        let tx = at(hours);
        paint(
            dst,
            tx - thick * 0.5,
            line_y - thick * 2.0,
            thick,
            thick * 5.0,
            INK,
            1.0,
        );
        let lw = (fw * 0.3) as u32;
        let lx = (tx - lw as f32 / 2.0).max(fx).min(fx + fw - lw as f32);
        if lx < last_right {
            continue;
        }
        last_right = lx + lw as f32 * 0.8;
        let hour_text = hours_text(hours);
        words(
            dst,
            &hour_text,
            (lx as u32, (line_y - thick * 2.0) as u32 - tag_h, lw, tag_h),
            tag_h as f32 * 0.8,
            tag_h as f32 * 0.5,
            FAINT,
            Align::Centre,
        );
        words(
            dst,
            name,
            (lx as u32, label_y, lw, tag_h),
            tag_h as f32 * 0.8,
            tag_h as f32 * 0.5,
            INK,
            Align::Centre,
        );
    }
    // The player's mark: a small triangle pointing down at the track.
    let mx = at(r.played);
    let tri = thick * 3.2;
    let top = line_y - thick * 0.6 - tri;
    let rows = tri.ceil() as u32;
    for i in 0..rows {
        let t = i as f32 / rows as f32;
        let half = tri * 0.55 * (1.0 - t);
        paint(dst, mx - half, top + i as f32, half * 2.0, 1.0, ACCENT, 1.0);
    }
}

fn hours_text(h: f32) -> String {
    if h < 1.0 {
        format!("{}m", (h * 60.0).round())
    } else if h < 10.0 && (h * 2.0).fract() == 0.0 && h.fract() != 0.0 {
        format!("{h:.1}h")
    } else {
        format!("{}h", h.round())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slot_store::Platform;

    fn cart(platform: Platform, shell: Option<&str>) -> Cart {
        Cart {
            platform,
            stem: "Golden Sun".into(),
            rom: "a.gba".into(),
            label: None,
            title: "Golden Sun".into(),
            code: String::new(),
            shell: shell.and_then(slot_store::ShellChoice::parse),
            tags: Vec::new(),
        }
    }

    fn info() -> BackInfo {
        BackInfo {
            title: "Golden Sun".into(),
            played: "6h 10m played".into(),
            detail: "4 sessions".into(),
            note: "About 17 hours of story left".into(),
            ruler: Some(Ruler {
                main: 23.0,
                plus: Some(28.5),
                all: Some(40.0),
                played: 6.2,
            }),
            achievements: Some((15, 34)),
        }
    }

    #[test]
    fn the_back_is_twice_the_face_and_follows_the_shell_colour() {
        let red = back_face(&cart(Platform::Gba, Some("auto c02020 solid")), &info());
        let blue = back_face(&cart(Platform::Gba, Some("auto 2040c0 solid")), &info());
        assert_eq!((red.w, red.h), (crate::CART_W * 2, crate::CART_H * 2));
        // A point on the plastic, outside the sticker.
        let i = ((20 * red.w + red.w / 2) * 4) as usize;
        assert!(red.rgba[i] > red.rgba[i + 2], "red shell");
        assert!(blue.rgba[i + 2] > blue.rgba[i], "blue shell");
    }

    #[test]
    fn a_clear_cart_is_solid_once_its_board_is_behind_it() {
        let c = cart(Platform::Gba, Some("auto 6080c0 clear"));
        let back = back_face(&c, &info());
        let i = ((back.h / 2 * back.w + 30) * 4) as usize;
        assert!(back.rgba[i + 3] > 240, "alpha {}", back.rgba[i + 3]);
    }

    #[test]
    fn the_side_takes_the_shell_colour() {
        let e = back_edge(&cart(Platform::Gb, Some("auto 20a040 solid")), 48, 12);
        let i = ((e.h / 2 * e.w + 36) * 4) as usize;
        assert!(e.rgba[i + 1] > e.rgba[i] && e.rgba[i + 1] > e.rgba[i + 2]);
        assert_eq!(e.w, 48);
    }

    #[test]
    fn a_title_too_long_for_the_sticker_is_cut_short() {
        let mut i = info();
        i.title = "Legend of Zelda, The - Link's Awakening DX (USA, Europe) (Rev 2)".repeat(4);
        let back = back_face(&cart(Platform::Gbc, None), &i);
        assert!(back.w > 0);
    }

    #[test]
    fn hours_read_simply() {
        assert_eq!(hours_text(0.5), "30m");
        assert_eq!(hours_text(14.5), "15h");
        assert_eq!(hours_text(2.5), "2.5h");
        assert_eq!(hours_text(23.0), "23h");
    }
}

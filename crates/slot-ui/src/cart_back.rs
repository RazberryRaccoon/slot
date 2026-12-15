//! The back of a cart, for turning it over on the shelf: the cart's own shell (its colour and
//! finish, with the board showing through a clear one) seen from behind, with a label where
//! the front's label would be, and the plastic side the turn shows. The label is printed like
//! slot's own device sticker (About): black, small white capitals, a white panel with a
//! barcode and a big number, the play time here.

// Pixel loops index several channel arrays at once; plain index loops read clearest.
#![allow(clippy::needless_range_loop)]

use slot_store::Cart;

use crate::cart::{bare_face, cart_backing, cart_interior, gb_shell_of, is_clear, label_box};
use crate::text::{self, Layout};
use crate::CartFace;

/// Backs are painted at twice the shelf size: the turned cart is held up larger.
pub const BACK_SCALE: u32 = 2;

/// The device sticker's black and white.
const BLACK: [u8; 3] = [0x23, 0x1f, 0x20];
const WHITE: [u8; 3] = [0xf4, 0xf2, 0xee];
/// Small print on the black, a step down from white.
const SOFT: [u8; 3] = [0xb4, 0xb0, 0xaa];

/// The story / extras / 100% times and how far the player is, in hours.
#[derive(Clone, Debug, PartialEq)]
pub struct Ruler {
    pub main: f32,
    pub plus: Option<f32>,
    pub all: Option<f32>,
    pub played: f32,
    /// Where you are on the story in typical hours (the shared estimate): the percent is this
    /// over the story's hours.
    pub along: f32,
}

/// What the sticker says. Lines left empty are left off.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BackInfo {
    pub title: String,
    /// Seconds played, here and elsewhere.
    pub played_secs: u64,
    pub sessions: u32,
    /// The first day played, "Dec 10, 2025", when the clock is set.
    pub since: Option<String>,
    /// "About 17 hours of story left".
    pub note: String,
    pub ruler: Option<Ruler>,
    /// Unlocked of all.
    pub achievements: Option<(u32, u32)>,
}

/// The shell from behind with the sticker on, at `BACK_SCALE` times the face size.
pub fn back_face(cart: &Cart, info: &BackInfo) -> CartFace {
    let gba = gb_shell_of(cart).is_none();
    let mut plain = bare_face(cart);
    smooth_logo(&mut plain, gba);
    let shell = mirrored(&solid(cart, plain));
    let mut back = upscale(&shell, BACK_SCALE);
    let (lx, ly, lw, lh) = label_box(cart);
    let k = BACK_SCALE;
    let x = (shell.w - lx - lw) * k;
    let code = cart_code(cart);
    label(&mut back, (x, ly * k, lw * k, lh * k), info, &code);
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
/// How much smaller than the face its shadow is painted: it's all blur, so the screen can
/// enlarge it with no loss.
const SHADOW_SHRINK: u32 = 4;
/// The shadow's blur, in shrunk pixels.
const SHADOW_SIGMA: f32 = 5.0;

/// A soft shadow for a face: its outline in black, shrunk and blurred with a true Gaussian, on
/// a clear margin wide enough for the blur to fade to nothing. Returns the picture and the
/// margin on each side as a share of the face's width and height, so it can be drawn over the
/// face's rectangle grown by that much.
pub fn soft_shadow(face: &CartFace) -> (CartFace, f32, f32) {
    let k = SHADOW_SHRINK;
    let (sw, sh) = (face.w / k, face.h / k);
    let pad = (SHADOW_SIGMA * 3.0).ceil() as u32;
    let (w, h) = (sw + 2 * pad, sh + 2 * pad);
    let mut a = vec![0f32; (w * h) as usize];
    for y in 0..sh {
        for x in 0..sw {
            let mut sum = 0u32;
            for dy in 0..k {
                for dx in 0..k {
                    let i = (((y * k + dy) * face.w + x * k + dx) * 4 + 3) as usize;
                    sum += u32::from(face.rgba[i]);
                }
            }
            a[((y + pad) * w + x + pad) as usize] = sum as f32 / (k * k * 255) as f32;
        }
    }
    let r = pad as i32;
    let kernel: Vec<f32> = {
        let raw: Vec<f32> = (-r..=r)
            .map(|i| (-(i * i) as f32 / (2.0 * SHADOW_SIGMA * SHADOW_SIGMA)).exp())
            .collect();
        let total: f32 = raw.iter().sum();
        raw.into_iter().map(|v| v / total).collect()
    };
    let pass = |src: &[f32], horizontal: bool| {
        let mut out = vec![0f32; src.len()];
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let mut v = 0.0;
                for (j, kv) in kernel.iter().enumerate() {
                    let o = j as i32 - r;
                    let (sx, sy) = if horizontal { (x + o, y) } else { (x, y + o) };
                    if sx >= 0 && sy >= 0 && sx < w as i32 && sy < h as i32 {
                        v += kv * src[(sy * w as i32 + sx) as usize];
                    }
                }
                out[(y * w as i32 + x) as usize] = v;
            }
        }
        out
    };
    let a = pass(&pass(&a, true), false);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for (px, v) in rgba.chunks_exact_mut(4).zip(a) {
        px[3] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    (
        CartFace { w, h, rgba },
        pad as f32 / sw as f32,
        pad as f32 / sh as f32,
    )
}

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

/// A cart's back has no logo moulded in. Each row of the logo's area is blended across from
/// the plain plastic either side of it on that row (the moulding around it keeps its shading),
/// then given the grain and sparkle of the cart's plain side, picked at random so no pattern
/// repeats.
fn smooth_logo(face: &mut CartFace, gba: bool) {
    let src = face.rgba.clone();
    let (w, h) = (face.w, face.h);
    let px = |x: u32, y: u32| ((y.min(h - 1) * w + x.min(w - 1)) * 4) as usize;
    let luma = |i: usize| {
        (i32::from(src[i]) * 77 + i32::from(src[i + 1]) * 150 + i32::from(src[i + 2]) * 29) >> 8
    };
    // (logo columns, logo rows, plain side plastic to borrow grain from: columns, rows)
    let ((x0, x1), (y0, y1), (gx0, gx1), (gy0, gy1)) = match gba {
        // GBA: the strip is the body plastic; its grain comes from the cart's plain left side.
        true => (
            (78u32, 276u32),
            (25u32, 48u32),
            (14u32, 42u32),
            (70u32, 190u32),
        ),
        // Game Boy: the plate is its own smoother plastic; grain from the plate above the logo.
        false => ((55, 257), (44, 70), (90, 220), (27, 41)),
    };
    // Each grain row's own middle, so a row's shading isn't mistaken for grain.
    let row_mid: Vec<i32> = (gy0..gy1)
        .map(|y| {
            let mut l: Vec<i32> = (gx0..gx1).map(|x| luma(px(x, y))).collect();
            l.sort_unstable();
            l[l.len() / 2]
        })
        .collect();
    let mut seed = 0x2545_f491u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    // Which plastic each row blends between: the middle of a few columns on each side, so one
    // glitter fleck beside the logo can't streak across the row (Game Boy plates are smooth,
    // and their ends curve, so they use the one column next to the logo).
    let reach = if gba { 6 } else { 1 };
    let middle = |xs: std::ops::Range<u32>, y: u32| {
        let mut v: Vec<usize> = xs.map(|x| px(x, y)).collect();
        v.sort_by_key(|&i| luma(i));
        v[v.len() / 2]
    };
    for y in y0..y1 {
        let (l, r) = (middle(x0 - reach..x0, y), middle(x1..x1 + reach, y));
        for x in x0..x1 {
            let t = (x - x0 + 1) as f32 / (x1 - x0 + 1) as f32;
            let gy = gy0 + next() % (gy1 - gy0);
            let g = px(gx0 + next() % (gx1 - gx0), gy);
            let dev = (luma(g) - row_mid[(gy - gy0) as usize]).clamp(-10, 90) as f32;
            let d = px(x, y);
            for c in 0..3 {
                let base = f32::from(src[l + c]) * (1.0 - t) + f32::from(src[r + c]) * t;
                face.rgba[d + c] = (base + dev).round().clamp(0.0, 255.0) as u8;
            }
            let a = f32::from(src[l + 3]) * (1.0 - t) + f32::from(src[r + 3]) * t;
            face.rgba[d + 3] = a.round() as u8;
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

/// What the barcode spells: the game's code (AGB-BZME) when the ROM header has one, else a
/// number made from its name, so every game's is its own and never changes.
fn cart_code(cart: &Cart) -> String {
    let code: String = cart
        .code
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if code.len() >= 4 {
        return code;
    }
    let mut h: u32 = 0x811c_9dc5;
    for b in cart.stem.bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    format!("SLOT-{:06}", h % 1_000_000)
}

/// Text in capitals with the device sticker's open tracking, shrunk to fit its box (then cut
/// short with "…"), top-aligned. Returns the size it was drawn at.
fn caps(
    dst: &mut CartFace,
    text: &str,
    (x, y, w): (f32, f32, f32),
    px: f32,
    colour: [u8; 3],
    align: Align,
) -> f32 {
    let Some(font) = text::label_font() else {
        return px;
    };
    let text = text.to_uppercase();
    if text.is_empty() || w < 4.0 {
        return px;
    }
    let track = |px: f32| px * 0.1;
    let mut px = px;
    let min = px * 0.62;
    while px > min && text::line_width(font, &text, px, track(px)) > w {
        px -= 0.5;
    }
    let mut line = text.clone();
    let mut keep: Vec<char> = text.chars().collect();
    while keep.len() > 1 && text::line_width(font, &line, px, track(px)) > w {
        keep.pop();
        let kept: String = keep.iter().collect();
        line = format!("{}…", kept.trim_end());
    }
    let width = text::line_width(font, &line, px, track(px));
    let pen = match align {
        Align::Left => 0.0,
        Align::Centre => (w - width) / 2.0,
        Align::Right => w - width,
    };
    let (bw, bh) = (w.ceil() as u32, (px * 1.6).ceil() as u32);
    let layout = Layout {
        lines: vec![line],
        px,
        tracking: track(px),
    };
    let cov = text::coverage_left(bw, bh, &layout, pen.max(0.0));
    let (x0, y0) = (x.round() as i64, (y - px * 0.18).round() as i64);
    for (i, a) in cov.into_iter().enumerate() {
        if a == 0 {
            continue;
        }
        let (cx, cy) = (x0 + (i as u32 % bw) as i64, y0 + (i as u32 / bw) as i64);
        if cx < 0 || cy < 0 || cx >= dst.w as i64 || cy >= dst.h as i64 {
            continue;
        }
        let o = ((cy as u32 * dst.w + cx as u32) * 4) as usize;
        let a = f32::from(a) / 255.0;
        for c in 0..3 {
            let d = f32::from(dst.rgba[o + c]);
            dst.rgba[o + c] = (d + (f32::from(colour[c]) - d) * a).round() as u8;
        }
    }
    px
}

/// A rounded rectangle, with a fine grain so it reads as printed stock, not flat paint.
fn card(
    dst: &mut CartFace,
    (x, y, w, h): (f32, f32, f32, f32),
    r: f32,
    colour: [u8; 3],
    seed: u32,
) {
    let mut seed = seed | 1;
    let (x0, y0) = (x.floor().max(0.0) as u32, y.floor().max(0.0) as u32);
    let x1 = ((x + w).ceil() as u32).min(dst.w);
    let y1 = ((y + h).ceil() as u32).min(dst.h);
    for py in y0..y1 {
        for px in x0..x1 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            // Coverage of this pixel by the rounded shape, from its centre's distance.
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let cx = fx.clamp(x + r, x + w - r);
            let cy = fy.clamp(y + r, y + h - r);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() - r;
            let edge_x = (fx - x).min(x + w - fx) + 0.5;
            let edge_y = (fy - y).min(y + h - fy) + 0.5;
            let a = (0.5 - d).clamp(0.0, 1.0) * edge_x.clamp(0.0, 1.0) * edge_y.clamp(0.0, 1.0);
            if a <= 0.0 {
                continue;
            }
            let n = (seed % 7) as f32 - 3.0;
            let i = ((py * dst.w + px) * 4) as usize;
            for c in 0..3 {
                let want = (f32::from(colour[c]) + n).clamp(0.0, 255.0);
                let d = f32::from(dst.rgba[i + c]);
                dst.rgba[i + c] = (d + (want - d) * a).round() as u8;
            }
            // Paper is opaque: on a clear shell nothing behind it shows through.
            let da = f32::from(dst.rgba[i + 3]);
            dst.rgba[i + 3] = (da + (255.0 - da) * a).round() as u8;
        }
    }
}

/// The label on the back, laid out like slot's device sticker: the game's name across the top,
/// How Long to Beat and the play history down the left in small capitals, and on the right a
/// white panel with a barcode over the play time in big figures, with how far through the story
/// in a box beside it (where the device sticker has its check digit).
fn label(dst: &mut CartFace, (x, y, w, h): (u32, u32, u32, u32), info: &BackInfo, code: &str) {
    // The label sits a little inside the recess, a soft shadow under its lower edge.
    let inset = (w.min(h) as f32 * 0.03).round();
    let (x, y) = (x as f32 + inset, y as f32 + inset);
    let (w, h) = (w as f32 - 2.0 * inset, h as f32 - 2.0 * inset);
    let r = w.min(h) * 0.035;
    for i in 1..=4 {
        let s = i as f32;
        paint(dst, x + s * 0.4, y + s * 0.9, w, h, [0, 0, 0], 0.06);
    }
    card(dst, (x, y, w, h), r, BLACK, 0x9e37_79b9);

    // Sizes follow the label's width, so the tall Game Boy label and the wide GBA one match.
    let u = w / 100.0;
    let m = 5.0 * u;
    let (left, right) = (x + m, x + w - m);
    let bottom = y + h - m * 0.9;
    let title = info.title.to_uppercase();
    let font = text::label_font();
    let fits = |s: &str, px: f32| {
        font.is_some_and(|f| text::line_width(f, s, px, px * 0.1) <= right - left)
    };
    let rows = left_rows(info);
    // A tall label (Game Boy) stacks: name, the lines, then the panel across the foot with the
    // note beside it. A wide one (GBA) puts the panel to the right of the lines.
    let tall = h > w * 0.7;
    let stacked_panel = (right - left) * 0.58 * 0.5;
    // Everything scales together so the left column just fills the label: smaller on the
    // wide GBA label with a two-line name, larger on the tall Game Boy one.
    let mut scale = 1.0f32;
    let mut lines: Vec<String> = Vec::new();
    for _ in 0..4 {
        let head = 6.6 * u * scale;
        lines = match fits(&title, head * 0.8) {
            true => vec![title.clone()],
            false => match title_split(&title) {
                Some((a, b)) => vec![a, b],
                None => vec![title.clone()],
            },
        };
        let title_h = lines.len() as f32 * head * 1.22 + head * 0.35 + 3.2 * u * scale;
        let room =
            bottom - (y + m * 0.9) - title_h - if tall { stacked_panel + 3.0 * u } else { 0.0 };
        let need = rows * 4.3 * u * 1.55;
        scale = (room / need).clamp(0.55, 1.45);
    }
    let head = 6.6 * u * scale;
    let body = 4.3 * u * scale;
    let line = body * 1.55;

    // The name across the top, on two lines when it needs them.
    let mut cy = y + m * 0.9;
    for t in &lines {
        caps(dst, t, (left, cy, right - left), head, WHITE, Align::Left);
        cy += head * 1.22;
    }
    cy += head * 0.35;
    paint(dst, left, cy, right - left, (0.35 * u).max(1.0), SOFT, 0.7);
    cy += 3.2 * u;

    // Left column: How Long to Beat, then the history.
    let split = left + (right - left) * 0.47;
    let col = match tall {
        true => right - left,
        false => split - left - 2.0 * u,
    };
    let top = cy;
    // (text, colour, extra space after it as a share of a line)
    let mut rows: Vec<(String, [u8; 3], f32)> = Vec::new();
    if let Some(r) = &info.ruler {
        rows.push(("How long to beat".into(), SOFT, 0.0));
        rows.push((format!("Story : {}", hours_long(r.main)), WHITE, 0.0));
        if let Some(p) = r.plus {
            rows.push((format!("+ Extras : {}", hours_long(p)), WHITE, 0.0));
        }
        if let Some(a) = r.all {
            rows.push((format!("100% : {}", hours_long(a)), WHITE, 0.0));
        }
        if let Some(last) = rows.last_mut() {
            last.2 = 0.35;
        }
    }
    if info.sessions > 0 {
        rows.push((format!("Sessions : {}", info.sessions), WHITE, 0.0));
    }
    if let Some(since) = &info.since {
        rows.push((format!("Started : {since}"), WHITE, 0.0));
    }
    if let Some((got, all)) = info.achievements {
        rows.push((format!("Achievements : {got} / {all}"), WHITE, 0.0));
    }
    // One size for the whole column, the largest at which every line fits.
    let texts: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    let col_px = fit_px(&texts, col, body);
    for (t, colour, after) in &rows {
        caps(dst, t, (left, cy, col), col_px, *colour, Align::Left);
        cy += line + line * after;
    }

    // Right: the white panel, a barcode over the play time.
    let (px0, pw, top, ph, note, note_box) = match tall {
        true => {
            let pw = (right - left) * 0.58;
            let ph = stacked_panel.min(bottom - cy - line * 0.2).max(line * 3.0);
            let top = bottom - ph;
            let nx = left + pw + 3.0 * u;
            let note = note_lines(&info.note, right - nx, body);
            let nh = note.len() as f32 * line * 0.95;
            let ny = top + (ph - nh) / 2.0 + line * 0.1;
            (left, pw, top, ph, note, (nx, ny, right - nx))
        }
        false => {
            let px0 = split + 2.0 * u;
            let pw = right - px0;
            // Always one line under the barcode, shrunk to the panel's width if need be.
            let note: Vec<String> = match info.note.is_empty() {
                true => Vec::new(),
                false => vec![info.note.to_uppercase()],
            };
            let note_h = note.len() as f32 * line * 0.95 + line * 0.45;
            let ph = (bottom - top - note_h).min(pw * 0.62).max(line * 3.0);
            (px0, pw, top, ph, note, (px0, top + ph + line * 0.45, pw))
        }
    };
    card(dst, (px0, top, pw, ph), r * 0.6, WHITE, 0x85eb_ca6b);
    let bars_h = ph * 0.42;
    barcode(
        dst,
        code,
        (px0 + pw * 0.08, top + ph * 0.1, pw * 0.84, bars_h),
    );
    let fig_y = top + ph * 0.1 + bars_h + ph * 0.07;
    let fig = (ph * 0.27).min(pw * 0.16);
    let played = played_figure(info.played_secs);
    let pct = info
        .ruler
        .as_ref()
        .filter(|_| info.played_secs > 0)
        .map(|r| {
            let p = (r.along / r.main * 100.0).round().clamp(0.0, 999.0);
            format!("{p}%")
        });
    let box_w = pct.as_ref().map_or(0.0, |_| fig * 2.3);
    let text_w = pw * 0.86 - box_w - if box_w > 0.0 { fig * 0.4 } else { 0.0 };
    let drawn = caps(
        dst,
        &played,
        (px0 + pw * 0.07, fig_y, text_w),
        fig,
        BLACK,
        Align::Left,
    );
    if let Some(pct) = pct {
        let bx = px0 + pw * 0.93 - box_w;
        let bh = drawn * 1.25;
        let t = (fig * 0.08).max(1.5);
        let by = fig_y - drawn * 0.05;
        paint(dst, bx, by, box_w, t, BLACK, 1.0);
        paint(dst, bx, by + bh - t, box_w, t, BLACK, 1.0);
        paint(dst, bx, by, t, bh, BLACK, 1.0);
        paint(dst, bx + box_w - t, by, t, bh, BLACK, 1.0);
        caps(
            dst,
            &pct,
            (
                bx + t * 2.0,
                by + (bh - drawn * 0.7) / 2.0 + drawn * 0.08,
                box_w - t * 4.0,
            ),
            drawn * 0.7,
            BLACK,
            Align::Centre,
        );
    }

    // Under the panel, right-aligned like the device sticker's small print: what's left.
    let (nx, mut ny, nw) = note_box;
    let note_px = fit_px(
        &note.iter().map(String::as_str).collect::<Vec<_>>(),
        nw,
        body,
    );
    for n in &note {
        caps(dst, n, (nx, ny, nw), note_px, SOFT, Align::Right);
        ny += line * 0.95;
    }
}

/// The largest size up to `px` at which every line, in capitals, fits `w`.
fn fit_px(lines: &[&str], w: f32, px: f32) -> f32 {
    let Some(font) = text::label_font() else {
        return px;
    };
    let mut px = px;
    while px > 4.0
        && lines
            .iter()
            .any(|l| text::line_width(font, &l.to_uppercase(), px, px * 0.1) > w)
    {
        px -= 0.25;
    }
    px
}

/// How many lines the left column takes, for sizing.
fn left_rows(info: &BackInfo) -> f32 {
    let mut n = 0.0;
    if let Some(r) = &info.ruler {
        n += 2.35 + f32::from(u8::from(r.plus.is_some())) + f32::from(u8::from(r.all.is_some()));
    }
    n += f32::from(u8::from(info.sessions > 0));
    n += f32::from(u8::from(info.since.is_some()));
    n += f32::from(u8::from(info.achievements.is_some()));
    f32::max(n, 3.0)
}

/// The note under the panel: one line if it fits at body size, else two balanced ones.
fn note_lines(note: &str, w: f32, px: f32) -> Vec<String> {
    let note = note.to_uppercase();
    if note.is_empty() {
        return Vec::new();
    }
    let fits = text::label_font().is_some_and(|f| text::line_width(f, &note, px, px * 0.1) <= w);
    match fits {
        true => vec![note],
        false => title_split(&note).map_or(vec![note], |(a, b)| vec![a, b]),
    }
}

/// The play time as the panel's big figures: "6H 10M", "45M", "NEW" for a game not played.
fn played_figure(secs: u64) -> String {
    let mins = secs / 60;
    match (mins / 60, mins % 60) {
        (0, 0) if secs == 0 => "New".to_string(),
        (0, m) => format!("{}M", m.max(1)),
        (h, m) => format!("{h}H {m:02}M"),
    }
}

/// "16 hrs", "1 hr", "40 min", "2.5 hrs".
fn hours_long(h: f32) -> String {
    let t = hours_text(h);
    if let Some(m) = t.strip_suffix('m') {
        return format!("{m} min");
    }
    let n = t.trim_end_matches('h');
    match n {
        "1" => "1 hr".to_string(),
        n => format!("{n} hrs"),
    }
}

/// Code 39 bars filling a box, the way the device sticker draws its serial.
fn barcode(dst: &mut CartFace, payload: &str, (x, y, w, h): (f32, f32, f32, f32)) {
    let Some(run) = crate::barcode::code39(&format!("*{payload}*")) else {
        return;
    };
    let units: f32 = run
        .iter()
        .map(|wide| {
            if *wide {
                crate::barcode::CODE39_WIDE
            } else {
                crate::barcode::CODE39_NARROW
            }
        })
        .sum::<f32>()
        + (run.len() / 9) as f32 * crate::barcode::CODE39_NARROW;
    let unit = w / units;
    let mut bx = x;
    for chunk in run.chunks_exact(9) {
        for (n, wide) in chunk.iter().enumerate() {
            let ew = unit
                * if *wide {
                    crate::barcode::CODE39_WIDE
                } else {
                    crate::barcode::CODE39_NARROW
                };
            if n % 2 == 0 {
                paint(dst, bx, y, ew, h, BLACK, 1.0);
            }
            bx += ew;
        }
        bx += unit * crate::barcode::CODE39_NARROW;
    }
}

/// Two lines for a long name: after a colon or dash when there is one, else at the word break
/// that leaves the longer line shortest.
fn title_split(title: &str) -> Option<(String, String)> {
    for sep in [": ", " - "] {
        if let Some((a, b)) = title.split_once(sep) {
            return Some((format!("{}{}", a, sep.trim_end()), b.to_string()));
        }
    }
    let words: Vec<&str> = title.split_whitespace().collect();
    (1..words.len())
        .map(|i| (words[..i].join(" "), words[i..].join(" ")))
        .min_by_key(|(a, b)| a.len().max(b.len()))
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
            played_secs: 6 * 3600 + 600,
            sessions: 4,
            since: Some("Dec 10, 2025".into()),
            note: "15 hrs of story left".into(),
            ruler: Some(Ruler {
                main: 23.0,
                plus: Some(28.5),
                all: Some(40.0),
                played: 6.2,
                along: 6.2,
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
    fn the_panel_figures_read_simply() {
        assert_eq!(played_figure(0), "New");
        assert_eq!(played_figure(20), "1M");
        assert_eq!(played_figure(45 * 60), "45M");
        assert_eq!(played_figure(6 * 3600 + 600), "6H 10M");
        assert_eq!(hours_long(16.0), "16 hrs");
        assert_eq!(hours_long(1.0), "1 hr");
        assert_eq!(hours_long(0.5), "30 min");
    }

    #[test]
    fn hours_read_simply() {
        assert_eq!(hours_text(0.5), "30m");
        assert_eq!(hours_text(14.5), "15h");
        assert_eq!(hours_text(2.5), "2.5h");
        assert_eq!(hours_text(23.0), "23h");
    }

    #[test]
    fn the_label_is_opaque_on_a_clear_cart() {
        let back = back_face(&cart(Platform::Gba, Some("auto 20a040 clear")), &info());
        // Middle of the white panel, right of centre.
        let (x, y) = (back.w * 2 / 3, back.h * 2 / 3);
        let i = ((y * back.w + x) * 4) as usize;
        assert_eq!(back.rgba[i + 3], 255);
    }
}

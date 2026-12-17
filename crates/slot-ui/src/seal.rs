//! The gold foil seal on a cart whose game slot has a guide for: "Guide Inside", stuck over the
//! label's top left corner.

use slot_gfx::{Draw, TexId};

use crate::cart::{label_rect, CartFace, CART_W, GB_CART_W};
use crate::silhouette::GbShell;
use crate::text::{label_font, line_width};

/// Across, shadow and all, on a cart at the front of the shelf.
pub const SEAL_PX: u32 = 60;
/// The foil's own radius.
const R: f32 = 25.0;
const TEETH: f32 = 24.0;
const TILT: f32 = 12.0;
const INK: [f32; 3] = [74.0, 42.0, 4.0];
const FOIL: [f32; 3] = [214.0, 164.0, 52.0];
/// Samples across one pixel.
const FINE: usize = 4;

struct Words {
    cover: Vec<f32>,
    size: usize,
}

/// The two words, upright, at `FINE` samples to the pixel, centred on the seal.
fn words() -> Words {
    let size = SEAL_PX as usize * FINE;
    let mut cover = vec![0.0f32; size * size];
    if let Some(font) = label_font() {
        for (word, px, middle) in [("GUIDE", 11.0, -5.5), ("INSIDE", 8.0, 5.5)] {
            let px = px * FINE as f32;
            let tall = font.metrics('E', px).height as f32;
            let base = (SEAL_PX as f32 / 2.0 + middle) * FINE as f32 + tall / 2.0;
            let mut pen = (size as f32 - line_width(font, word, px, 0.0)) / 2.0;
            for ch in word.chars() {
                let (m, glyph) = font.rasterize(ch, px);
                let left = (pen + m.xmin as f32).round() as i32;
                let top = (base - (m.ymin + m.height as i32) as f32).round() as i32;
                for (i, c) in glyph.iter().enumerate() {
                    let (x, y) = (left + (i % m.width) as i32, top + (i / m.width) as i32);
                    let on = 0..size as i32;
                    if on.contains(&x) && on.contains(&y) {
                        let at = &mut cover[y as usize * size + x as usize];
                        *at = at.max(*c as f32 / 255.0);
                    }
                }
                pen += m.advance_width;
            }
        }
    }
    Words { cover, size }
}

/// How far out the foil's toothed edge is in this direction.
fn edge(angle: f32) -> f32 {
    let t = (angle / std::f32::consts::TAU * TEETH).rem_euclid(1.0);
    R * (0.91 + 0.09 * (1.0 - (2.0 * t - 1.0).abs()))
}

/// The foil's colour `x`, `y` from its middle, before it's tilted; None off the foil.
fn foil(x: f32, y: f32, words: &Words) -> Option<[f32; 3]> {
    let out = x.hypot(y);
    let angle = y.atan2(x);
    if out > edge(angle) {
        return None;
    }
    let mix = |a: [f32; 3], b: [f32; 3], k: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k);
    // foil catches the light in two opposite wedges
    let light = 0.24 * (2.0 * angle - 70f32.to_radians()).cos();
    let mut c = match light > 0.0 {
        true => mix(FOIL, [255.0, 245.0, 200.0], light * 1.5),
        false => mix(FOIL, [90.0, 50.0, 0.0], -light),
    };
    if (out - R * 0.79).abs() < 0.55 {
        c = mix(c, [96.0, 58.0, 8.0], 0.9);
    }
    let half = SEAL_PX as f32 / 2.0;
    let at = |v: f32| ((v + half) * FINE as f32) as usize;
    let (wx, wy) = (at(x).min(words.size - 1), at(y).min(words.size - 1));
    Some(mix(c, INK, words.cover[wy * words.size + wx]))
}

pub fn seal_face() -> CartFace {
    let words = words();
    let half = SEAL_PX as f32 / 2.0;
    let (sin, cos) = TILT.to_radians().sin_cos();
    let n = (FINE * FINE) as f32;
    let mut rgba = Vec::with_capacity((SEAL_PX * SEAL_PX * 4) as usize);
    for py in 0..SEAL_PX {
        for px in 0..SEAL_PX {
            let (mut sum, mut hit, mut shade) = ([0.0f32; 3], 0.0, 0.0);
            for s in 0..FINE * FINE {
                let x = px as f32 + ((s % FINE) as f32 + 0.5) / FINE as f32 - half;
                let y = py as f32 + ((s / FINE) as f32 + 0.5) / FINE as f32 - half;
                // tilted anticlockwise, as a hand sticks it on
                if let Some(c) = foil(x * cos - y * sin, x * sin + y * cos, &words) {
                    hit += 1.0;
                    (0..3).for_each(|i| sum[i] += c[i]);
                }
                let under = R * 0.95 + 1.0 - (x - 0.8).hypot(y - 1.8);
                shade += ((under + 2.0) / 4.0).clamp(0.0, 1.0);
            }
            let (a, under) = (hit / n, shade / n * 0.5);
            let alpha = a + under * (1.0 - a);
            // straight alpha: the shadow is black, so only the foil adds colour
            rgba.extend(sum.map(|v| match alpha > 0.0 {
                true => (v / n / alpha).min(255.0) as u8,
                false => 0,
            }));
            rgba.push((alpha * 255.0) as u8);
        }
    }
    CartFace {
        rgba,
        w: SEAL_PX,
        h: SEAL_PX,
    }
}

/// The seal a cart wears: its picture, and the cart's shape (None for a GBA cart), which says
/// where its label is.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Seal {
    pub tex: TexId,
    pub shell: Option<GbShell>,
}

/// Where the seal sits on a cart of this shape (None = GBA) drawn in `cart` (x, y, w, h),
/// however big the cart is: over the label's top left corner.
pub fn seal_on(cart: [f32; 4], shell: Option<GbShell>) -> [f32; 4] {
    let [x, y, w, h] = cart;
    let (lx, ly, ..) = label_rect(shell);
    let wide = match shell {
        None => CART_W,
        Some(_) => GB_CART_W,
    };
    let s = w / wide as f32;
    let side = SEAL_PX as f32 * s;
    [
        x + lx * w + 4.0 * s - side / 2.0,
        y + ly * h + 6.0 * s - side / 2.0,
        side,
        side,
    ]
}

pub fn draw_seal(seal: Seal, cart: [f32; 4], alpha: f32, out: &mut Vec<Draw>) {
    let [x, y, w, h] = seal_on(cart, seal.shell);
    // at full size it's drawn pixel for pixel, which keeps the words sharp
    let (x, y) = match w == SEAL_PX as f32 {
        true => (x.round(), y.round()),
        false => (x, y),
    };
    out.push(Draw::Tex {
        x,
        y,
        w,
        h,
        tex: seal.tex,
        alpha,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seal_is_gold_with_dark_words_and_clear_corners() {
        let f = seal_face();
        assert_eq!(f.rgba.len(), (f.w * f.h * 4) as usize);
        let at = |x: u32, y: u32| &f.rgba[((y * f.w + x) * 4) as usize..][..4];
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(f.w - 1, f.h - 1)[3], 0);
        let solid: Vec<&[u8]> = f.rgba.chunks(4).filter(|p| p[3] == 255).collect();
        let dark = solid.iter().filter(|p| p[0] < 120).count();
        assert!(solid.len() > 1_500, "{}", solid.len());
        assert!((60..700).contains(&dark), "{dark} dark pixels of words");
        let gold = solid.iter().filter(|p| p[0] > 180 && p[2] < 160).count();
        assert!(gold * 2 > solid.len());
    }

    #[test]
    fn it_grows_and_shrinks_with_the_cart() {
        let big = seal_on([100.0, 50.0, 360.0, 211.0], None);
        let small = seal_on([100.0, 50.0, 180.0, 105.5], None);
        assert!((big[2] - 60.0).abs() < 0.01);
        assert!((small[2] - 30.0).abs() < 0.01);
        assert!(((big[0] - 100.0) / 2.0 - (small[0] - 100.0)).abs() < 0.01);
    }

    #[test]
    fn on_a_game_boy_cart_it_sits_on_that_label_s_corner() {
        use crate::cart::{GBC_LABEL_X, GBC_LABEL_Y, GB_CART_H, GB_LABEL_X, GB_LABEL_Y};
        let cart = [0.0, 0.0, GB_CART_W as f32, GB_CART_H as f32];
        let gb = seal_on(cart, Some(GbShell::Notched));
        let gbc = seal_on(cart, Some(GbShell::Rounded));
        assert!((gb[2] - SEAL_PX as f32).abs() < 0.01);
        let corner = |r: [f32; 4]| (r[0] + r[2] / 2.0 - 4.0, r[1] + r[3] / 2.0 - 6.0);
        let (x, y) = corner(gb);
        assert!((x - GB_LABEL_X as f32).abs() < 0.5 && (y - GB_LABEL_Y as f32).abs() < 0.5);
        let (x, y) = corner(gbc);
        assert!((x - GBC_LABEL_X as f32).abs() < 0.5 && (y - GBC_LABEL_Y as f32).abs() < 0.5);
    }
}

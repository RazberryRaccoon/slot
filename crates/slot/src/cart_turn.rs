//! Turning the selected cart over on the shelf to read its back (prototype).
//!
//! The carts are flat pictures, so the turn is faked: the cart lifts toward the player, then
//! spins about its upright axis drawn as thin perspective strips (a near edge taller than the far
//! one), dimming as it turns away from the light, and the back picture takes over past edge-on.

use slot_gfx::{Canvas, Draw, TexId};
use slot_ui::{ease, Millis, Placed};

pub const OPEN_MS: Millis = 520;
pub const CLOSE_MS: Millis = 440;
/// How long after leaving a menu B stays a plain B (players press it a few times to back out).
pub const GUARD_MS: Millis = 500;

/// Buttons that put a turned cart straight back and then do their usual job on the shelf.
pub fn interrupts(action: slot_input::Action) -> bool {
    use slot_input::{Action, Btn};
    match action {
        Action::GbaDown(b) => !matches!(b, Btn::A | Btn::B),
        Action::ShelfLeft
        | Action::ShelfRight
        | Action::QuickMenu
        | Action::GameMenu
        | Action::PreviousShelf
        | Action::NextShelf
        | Action::PreviousCollection
        | Action::NextCollection
        | Action::Favorite
        | Action::ForgetRecent
        | Action::SelectTap
        | Action::SelectHold
        | Action::FavoriteHold
        | Action::ForgetRecentHold
        | Action::Polaroids => true,
        _ => false,
    }
}

/// How much bigger than its shelf size the cart is held up to read.
const HOLD_GROW: f32 = 1.32;
/// Thin strips per face, so the stretched picture stays straight.
const STRIPS: usize = 24;
/// Strips the guide seal is drawn in, so it turns with the cart.
const SEAL_STRIPS: usize = 6;
/// Camera distance in cart widths: smaller is a stronger perspective.
const EYE: f32 = 2.4;
/// How dark the cart gets edge-on.
const SHADE: f32 = 0.55;

#[derive(Copy, Clone, Debug)]
pub struct CartTurn {
    started: Millis,
    close: Option<(Millis, f32)>,
}

impl CartTurn {
    pub fn open(now: Millis) -> Self {
        CartTurn {
            started: now,
            close: None,
        }
    }

    /// 0 = lying on the shelf face up, 1 = held up with its back to you.
    pub fn openness(&self, now: Millis) -> f32 {
        match self.close {
            None => (now.saturating_sub(self.started) as f32 / OPEN_MS as f32).min(1.0),
            Some((at, from)) => {
                let t = now.saturating_sub(at) as f32 / CLOSE_MS as f32;
                (from * (1.0 - t)).max(0.0)
            }
        }
    }

    pub fn closing(&self) -> bool {
        self.close.is_some()
    }

    pub fn close(&mut self, now: Millis) {
        if self.close.is_none() {
            self.close = Some((now, self.openness(now)));
        }
    }

    pub fn finished(&self, now: Millis) -> bool {
        self.close.is_some() && self.openness(now) <= 0.0
    }
}

/// How far off the shelf the cart is, for openness `p`.
pub fn lift(p: f32) -> f32 {
    ease((p / 0.55).min(1.0))
}

/// Where the cart is and how far round it has turned, for openness `p`.
/// The lift leads and the turn follows, so it clears the shelf before it spins.
pub fn pose(canvas: Canvas, rest: Placed, p: f32) -> (Placed, f32) {
    let lift = lift(p);
    let spin = ease(((p - 0.18) / 0.82).clamp(0.0, 1.0));
    // Held up bigger to read, but never taller than most of the screen (a Game Boy pak is tall).
    let grow = HOLD_GROW.min(canvas.h * 0.80 / rest.h).max(1.0);
    let (w, h) = (rest.w * grow, rest.h * grow);
    let held = Placed {
        x: (canvas.w - w) / 2.0,
        y: canvas.h * 0.45 - h / 2.0,
        w,
        h,
    };
    let mix = |a: f32, b: f32| a + (b - a) * lift;
    let at = Placed {
        x: mix(rest.x, held.x),
        y: mix(rest.y, held.y),
        w: mix(rest.w, held.w),
        h: mix(rest.h, held.h),
    };
    (at, spin * std::f32::consts::PI)
}

/// The pictures for one cart: its front, its back, the back's silhouette in black (for shading
/// and the shadow) and its side.
#[derive(Copy, Clone)]
pub struct Faces {
    pub front: TexId,
    pub back: TexId,
    pub shade: TexId,
    pub edge: TexId,
    /// A soft blurred shadow of the cart, with a clear margin of `shadow_pad` (share of the
    /// cart's width, height) on each side.
    pub shadow: TexId,
    pub shadow_pad: (f32, f32),
    /// The clear margin at the sides of the shell pictures, as a share of their width.
    pub inset: f32,
    /// The guide seal, on a cart that wears one.
    pub seal: Option<slot_ui::Seal>,
}

/// Depth over width: a GBA cart is about 8 mm thick on a 57 mm face, a Game Boy pak 8 on 57.
const DEPTH: f32 = 0.14;
/// Strips across the side.
const EDGE_STRIPS: usize = 4;

/// Draw the cart at `at` turned by `angle` (0 = front, PI = back) as a box: front and back faces
/// a cart's depth apart, the side between them, lit from the front, with a shadow under it
/// that grows with `lift` (0 on the shelf, 1 held up).
///
/// The shade texture is the back's silhouette; the front's silhouette is the same one read
/// mirrored, which is how the back already reads, so both faces shade with the back's mapping.
pub fn draw(at: Placed, angle: f32, lift: f32, faces: Faces, out: &mut Vec<Draw>) {
    let (cos, sin) = (angle.cos(), angle.sin());
    let (cx, cy) = (at.x + at.w / 2.0, at.y + at.h / 2.0);
    let (hw, hh) = (at.w / 2.0, at.h / 2.0);
    let ht = DEPTH * at.w / 2.0;
    let eye = EYE * at.w;
    // Scaled so the front face, unturned, is exactly `at`: no jump as the turn starts.
    let rest = (eye - ht) / eye;
    // A point of the box (x across, z toward the viewer) after the spin: screen x and scale.
    let project = |x: f32, z: f32| {
        let xr = x * cos + z * sin;
        let zr = -x * sin + z * cos;
        let f = rest * eye / (eye - zr);
        (cx + xr * f, f)
    };
    let quad = |a: (f32, f32), b: (f32, f32)| {
        [
            [a.0, cy - hh * a.1],
            [b.0, cy - hh * b.1],
            [b.0, cy + hh * b.1],
            [a.0, cy + hh * a.1],
        ]
    };

    // Shadow: one softly blurred picture of the cart's outline, pushed down and right and a
    // touch wider as it lifts, narrowing as the cart turns edge-on.
    if lift > 0.01 {
        let (dx, dy) = (10.0 * lift, 22.0 * lift);
        let spread = 1.0 + 0.04 * lift;
        let (w, h) = (at.w * spread * cos.abs().max(0.25), at.h * spread);
        let (pw, ph) = (w * faces.shadow_pad.0, h * faces.shadow_pad.1);
        let (l, r) = (cx + dx - w / 2.0 - pw, cx + dx + w / 2.0 + pw);
        let (t, b) = (cy + dy - h / 2.0 - ph, cy + dy + h / 2.0 + ph);
        out.push(Draw::Quad {
            corners: [[l, t], [r, t], [r, b], [l, b]],
            tex: faces.shadow,
            uv: [1.0, 0.0, -1.0, 1.0],
            alpha: 0.42 * lift,
        });
    }

    // The side that faces the viewer while turning (the left one, for this direction).
    if sin > 0.02 {
        let dark = 0.15 + 0.35 * (1.0 - sin);
        for i in 0..EDGE_STRIPS {
            let (a, b) = (
                i as f32 / EDGE_STRIPS as f32,
                (i + 1) as f32 / EDGE_STRIPS as f32,
            );
            let side = -hw + faces.inset * at.w;
            let pa = project(side, ht - a * 2.0 * ht);
            let pb = project(side, ht - b * 2.0 * ht);
            let corners = quad(pa, pb);
            out.push(Draw::Quad {
                corners,
                tex: faces.edge,
                uv: [a, 0.0, b - a, 1.0],
                alpha: 1.0,
            });
            out.push(Draw::Quad {
                corners,
                tex: faces.shade,
                uv: [0.5, 0.0, 0.0, 1.0],
                alpha: dark,
            });
        }
    }

    // The face toward the viewer.
    let showing_back = cos < 0.0;
    let (tex, z) = match showing_back {
        true => (faces.back, -ht),
        false => (faces.front, ht),
    };
    let dark = SHADE * (1.0 - cos.abs()).powf(1.5);
    for i in 0..STRIPS {
        let (a, b) = (i as f32 / STRIPS as f32, (i + 1) as f32 / STRIPS as f32);
        let pa = project(-hw + a * at.w, z);
        let pb = project(-hw + b * at.w, z);
        // The back reads left to right once turned round, so its picture runs the other way.
        let (u0, du) = if showing_back {
            (1.0 - a, a - b)
        } else {
            (a, b - a)
        };
        let corners = quad(pa, pb);
        out.push(Draw::Quad {
            corners,
            tex,
            uv: [u0, 0.0, du, 1.0],
            alpha: 1.0,
        });
    }
    if let Some(seal) = faces.seal.filter(|_| !showing_back) {
        let [sx, sy, sw, sh] = slot_ui::seal_on([0.0, 0.0, at.w, at.h], seal.shell);
        let (top, foot) = (sy - hh, sy + sh - hh);
        for i in 0..SEAL_STRIPS {
            let a = i as f32 / SEAL_STRIPS as f32;
            let b = (i + 1) as f32 / SEAL_STRIPS as f32;
            let (l, lf) = project(-hw + sx + a * sw, z);
            let (r, rf) = project(-hw + sx + b * sw, z);
            out.push(Draw::Quad {
                corners: [
                    [l, cy + top * lf],
                    [r, cy + top * rf],
                    [r, cy + foot * rf],
                    [l, cy + foot * lf],
                ],
                tex: seal.tex,
                uv: [a, 0.0, b - a, 1.0],
                alpha: 1.0,
            });
        }
    }
    if dark > 0.01 {
        for i in 0..STRIPS {
            let (a, b) = (i as f32 / STRIPS as f32, (i + 1) as f32 / STRIPS as f32);
            out.push(Draw::Quad {
                corners: quad(project(-hw + a * at.w, z), project(-hw + b * at.w, z)),
                tex: faces.shade,
                uv: [1.0 - a, 0.0, a - b, 1.0],
                alpha: dark,
            });
        }
    }
}

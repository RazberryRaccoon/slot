#![cfg(target_os = "macos")]
//! Frames of a cart turning over on the shelf, for looking at by eye.
//!
//!     SCRATCH_PNG_DIR=/some/dir cargo test -p slot --test proto_cart_turn -- --ignored --nocapture

mod common;

use std::collections::VecDeque;

use common::{clocked, tmp_root_with_carts};
use slot::frontend::Frontend;
use slot_gfx::{Compositor, HeadlessSurface, OUT_H, OUT_W};
use slot_input::{Btn, InputSource, Millis, RawEvent};
use slot_power::SimPlatform;

struct Script(VecDeque<Vec<RawEvent>>);

impl InputSource for Script {
    fn poll(&mut self, _now: Millis) -> Vec<RawEvent> {
        self.0.pop_front().unwrap_or_default()
    }
}

struct Rig {
    f: Frontend,
    c: Compositor,
    input: Script,
    now: Millis,
    _d: tempfile::TempDir,
    _surface: HeadlessSurface,
}

impl Rig {
    fn new(platform: slot_store::Platform, stem: &str) -> Option<Rig> {
        let surface = HeadlessSurface::new().ok()?;
        let mut c = Compositor::new(&surface).ok()?;
        let d = tmp_root_with_carts(&[
            "Apotris",
            "Boktai",
            "Drill Dozer",
            "Fusion",
            "Golden Sun",
            "Kirby",
            "Mother 3",
            "Wario Ware",
        ]);
        common::write_gb_cart(&d, "Catrap", "CATRAP");
        common::write_gb_cart(&d, "Tetris", "TETRIS");
        common::write_gb_cart(&d, "Metroid", "METROID");
        common::write_gb_cart(&d, "Kirby", "KIRBY");
        common::write_gb_cart(&d, "Zelda", "ZELDA");
        common::write_gb_cart(&d, "Pokemon", "POKEMON");
        clocked(d.path());
        let mut s = slot_store::read_slot_state(d.path());
        // PROTO_WALLPAPER=/path/to/Felt.png puts that wallpaper behind the shelf.
        if let Ok(wp) = std::env::var("PROTO_WALLPAPER") {
            let dir = d.path().join("Wallpapers");
            std::fs::create_dir_all(&dir).unwrap();
            let name = std::path::Path::new(&wp)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string();
            std::fs::copy(&wp, dir.join(&name)).unwrap();
            s.wallpaper = slot_store::WallpaperPick::File(name);
            s.wallpapers_given = true;
        }
        s.shelf = Some(match platform {
            slot_store::Platform::Gb => "gb".into(),
            _ => "gba".into(),
        });
        s.shelf_cart = Some(slot_store::Recent {
            platform,
            stem: stem.into(),
        });
        slot_store::write_slot_state(d.path(), &s).unwrap();
        let mut f = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
        f.upload_faces(&mut c);
        let now = f.app().now();
        let mut rig = Rig {
            f,
            c,
            input: Script(VecDeque::new()),
            now,
            _d: d,
            _surface: surface,
        };
        rig.settle(90);
        Some(rig)
    }

    fn step(&mut self, events: Vec<RawEvent>, ms: Millis) {
        self.input.0.push_back(events);
        self.now += ms;
        self.f
            .advance_at(&mut self.input, self.now, ms as f32 / 1000.0);
    }

    fn settle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.step(vec![], 16);
        }
    }

    fn frame(&mut self, name: &str) {
        self.f.compose(&mut self.c);
        let mut px = self.c.read_frame();
        // The screen ignores the frame's alpha; keep it out of the picture too.
        for p in px.chunks_exact_mut(4) {
            p[3] = 255;
        }
        let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") else {
            return;
        };
        let file = std::fs::File::create(format!("{dir}/turn-{name}.png")).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), OUT_W, OUT_H);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&px).unwrap();
    }

    /// Tap `btn`, then grab a frame every `every` ms for `frames` frames.
    fn film(&mut self, btn: Btn, prefix: &str, frames: usize, every: Millis) {
        self.step(vec![RawEvent::Down(btn)], 16);
        self.step(vec![RawEvent::Up(btn)], 16);
        for i in 0..frames {
            self.frame(&format!("{prefix}-{i:02}"));
            for _ in 0..(every / 16).max(1) {
                self.step(vec![], 16);
            }
        }
    }
}

#[test]
#[ignore]
fn gba_cart_turns_over_and_back() {
    let Some(mut rig) = Rig::new(slot_store::Platform::Gba, "Boktai") else {
        return;
    };
    rig.frame("gba-shelf");
    rig.film(Btn::B, "gba-over", 14, 32);
    rig.settle(30);
    rig.frame("gba-back");
    rig.film(Btn::B, "gba-return", 14, 32);
    rig.settle(30);
    rig.frame("gba-after");
}

#[test]
#[ignore]
fn gb_pak_turns_over() {
    let Some(mut rig) = Rig::new(slot_store::Platform::Gb, "Tetris") else {
        return;
    };
    rig.frame("gb-shelf");
    rig.film(Btn::B, "gb-over", 14, 32);
    rig.settle(30);
    rig.frame("gb-back");
}

#[test]
#[ignore]
fn core_picker_for_comparison() {
    let Some(mut rig) = Rig::new(slot_store::Platform::Gba, "Boktai") else {
        return;
    };
    rig.film(Btn::Start, "picker", 10, 48);
}

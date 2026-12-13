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
    _d: Option<tempfile::TempDir>,
    _surface: HeadlessSurface,
}

impl Rig {
    fn new(platform: slot_store::Platform, stem: &str) -> Option<Rig> {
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
        let root = d.path().to_path_buf();
        Rig::boot(root, Some(d), platform, stem)
    }

    /// slot on a whole card folder (a copy: slot writes its caches and state into it).
    fn on_card(
        root: std::path::PathBuf,
        platform: slot_store::Platform,
        stem: &str,
    ) -> Option<Rig> {
        Rig::boot(root, None, platform, stem)
    }

    fn boot(
        root: std::path::PathBuf,
        d: Option<tempfile::TempDir>,
        platform: slot_store::Platform,
        stem: &str,
    ) -> Option<Rig> {
        let surface = HeadlessSurface::new().ok()?;
        let mut c = Compositor::new(&surface).ok()?;
        clocked(&root);
        let mut s = slot_store::read_slot_state(&root);
        // PROTO_WALLPAPER=/path/to/Felt.png puts that wallpaper behind the shelf.
        if let Ok(wp) = std::env::var("PROTO_WALLPAPER") {
            let dir = root.join("Wallpapers");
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
            slot_store::Platform::Gbc => "gbc".into(),
            _ => "gba".into(),
        });
        s.shelf_cart = Some(slot_store::Recent {
            platform,
            stem: stem.into(),
        });
        slot_store::write_slot_state(&root, &s).unwrap();
        let mut f = Frontend::boot(Box::new(SimPlatform::at(root.clone())));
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

/// PROTO_CARD=/copy/of/card: the shelf with the card's own games, and three carts turned over.
#[test]
#[ignore]
fn the_real_card() {
    let Ok(card) = std::env::var("PROTO_CARD") else {
        return;
    };
    let card = std::path::PathBuf::from(card);
    let gbc = "Legend of Zelda, The - Link's Awakening DX (USA, Europe) (Rev 2) (SGB Enhanced) (GB Compatible)";
    for (platform, stem, name, turn) in [
        (
            slot_store::Platform::Gba,
            "Legend of Zelda, The - The Minish Cap (USA)",
            "card-gba",
            true,
        ),
        (
            slot_store::Platform::Gba,
            "Mario & Luigi - Superstar Saga (USA)",
            "card-gba2",
            true,
        ),
        (
            slot_store::Platform::Gb,
            "Kirby's Dream Land (USA, Europe)",
            "card-gb",
            true,
        ),
        (slot_store::Platform::Gbc, gbc, "card-gbc", true),
    ] {
        let Some(mut rig) = Rig::on_card(card.clone(), platform, stem) else {
            return;
        };
        rig.settle(60);
        rig.frame(name);
        if turn {
            rig.film(Btn::B, &format!("{name}-over"), 30, 16);
            rig.settle(30);
            rig.frame(&format!("{name}-back"));
            rig.film(Btn::B, &format!("{name}-return"), 30, 16);
            rig.settle(30);
            rig.frame(&format!("{name}-home"));
        }
    }
}

/// The bare shells, to measure where their moulding sits.
#[test]
#[ignore]
fn dump_bare_shells() {
    let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") else {
        return;
    };
    for (platform, name) in [
        (slot_store::Platform::Gba, "gba"),
        (slot_store::Platform::Gb, "gb"),
        (slot_store::Platform::Gbc, "gbc"),
    ] {
        let cart = slot_store::Cart {
            platform,
            stem: "X".into(),
            rom: "x".into(),
            label: None,
            title: "X".into(),
            code: String::new(),
            shell: None,
            tags: Vec::new(),
        };
        let f = slot_ui::bare_face(&cart);
        let file = std::fs::File::create(format!("{dir}/bare-{name}.png")).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), f.w, f.h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&f.rgba).unwrap();
    }
}

/// PROTO_CARD: start the shelf cart, play a few seconds, open the in-game menu.
#[test]
#[ignore]
fn the_in_game_play_line() {
    let Ok(card) = std::env::var("PROTO_CARD") else {
        return;
    };
    let Some(mut rig) = Rig::on_card(
        card.into(),
        slot_store::Platform::Gba,
        "Legend of Zelda, The - The Minish Cap (USA)",
    ) else {
        return;
    };
    let real = |rig: &mut Rig, secs: f32| {
        let until = std::time::Instant::now() + std::time::Duration::from_secs_f32(secs);
        while std::time::Instant::now() < until {
            rig.f.advance(&mut rig.input);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    };
    let tap = |rig: &mut Rig, btn: Btn| {
        rig.input.0.push_back(vec![RawEvent::Down(btn)]);
        rig.f.advance(&mut rig.input);
        rig.input.0.push_back(vec![RawEvent::Up(btn)]);
        rig.f.advance(&mut rig.input);
    };
    tap(&mut rig, Btn::A);
    real(&mut rig, 6.0);
    rig.frame("ingame-playing");
    tap(&mut rig, Btn::Menu);
    real(&mut rig, 1.0);
    rig.frame("ingame-menu");
}

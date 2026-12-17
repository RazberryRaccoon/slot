#![cfg(target_os = "macos")]

mod common;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use common::{clocked, tmp_root_with_carts};
use slot::frontend::Frontend;
use slot_gfx::{Compositor, HeadlessSurface, OUT_H, OUT_W};
use slot_input::{Btn, InputSource, Millis, RawEvent};
use slot_power::SimPlatform;
use slot_ui::{quick_row_top, QuickRow, MOUTH_H};

struct Script(VecDeque<Vec<RawEvent>>);

impl InputSource for Script {
    fn poll(&mut self, _now: Millis) -> Vec<RawEvent> {
        self.0.pop_front().unwrap_or_default()
    }
}

fn tap(f: &mut Frontend, input: &mut Script, btn: Btn) {
    input.0.push_back(vec![RawEvent::Down(btn)]);
    f.advance(input);
    input.0.push_back(vec![RawEvent::Up(btn)]);
    f.advance(input);
}

fn run_for(f: &mut Frontend, input: &mut Script, secs: f32) {
    let until = Instant::now() + Duration::from_secs_f32(secs);
    while Instant::now() < until {
        f.advance(input);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn at(px: &[u8], x: usize, y: usize) -> [u8; 3] {
    let o = (y * OUT_W as usize + x) * 4;
    [px[o], px[o + 1], px[o + 2]]
}

fn composed(f: &mut Frontend, c: &mut Compositor, name: &str) -> Vec<u8> {
    f.compose(c);
    let px = c.read_frame();
    if let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") {
        let path = format!("{dir}/in-game-menu-{name}.png");
        let file = std::fs::File::create(&path).expect("create png");
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), OUT_W, OUT_H);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()
            .expect("png header")
            .write_image_data(&px)
            .expect("png data");
    }
    px
}

fn bright(p: [u8; 3]) -> u32 {
    p.iter().map(|&c| u32::from(c)).sum()
}

#[test]
fn the_in_game_menu_darkens_the_game_and_screen_leaves_it_bare() {
    let Ok(surface) = HeadlessSurface::new() else {
        return;
    };
    let Ok(mut c) = Compositor::new(&surface) else {
        return;
    };
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    clocked(d.path());
    let mut f = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    f.upload_faces(&mut c);
    let mut input = Script(VecDeque::new());
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 4.0);
    tap(&mut f, &mut input, Btn::Menu);
    run_for(&mut f, &mut input, 0.1);
    let held = composed(&mut f, &mut c, "held");
    run_for(&mut f, &mut input, 0.4);
    assert_eq!(f.app().in_game_menu(), Some(QuickRow::Resume));
    let top = composed(&mut f, &mut c, "top");
    for btn in [Btn::Down, Btn::A, Btn::A] {
        tap(&mut f, &mut input, btn);
    }
    run_for(&mut f, &mut input, 0.3);
    assert_eq!(f.app().in_game_menu(), Some(QuickRow::Shader));
    let screen = composed(&mut f, &mut c, "screen");

    let panel = quick_row_top(
        slot_ui::Canvas::FRAMED,
        QuickRow::Shader,
        &f.app().in_game_hidden(),
    ) as usize
        - 16;
    let (mut probed, mut lit) = (0, 0);
    for y in (48..panel).step_by(17) {
        for x in (0..150).chain(570..OUT_W as usize).step_by(13) {
            let (bare, dark) = (at(&screen, x, y), at(&top, x, y));
            assert_eq!(
                at(&held, x, y),
                bare,
                "({x}, {y}): the menu drew inside the double tap window"
            );
            for ch in 0..3 {
                let want = f32::from(bare[ch]) * 0.2;
                assert!(
                    (f32::from(dark[ch]) - want).abs() <= 3.0,
                    "({x}, {y}) channel {ch}: bare {} drew {} under the scrim, want about {want}",
                    bare[ch],
                    dark[ch]
                );
            }
            probed += 1;
            lit += usize::from(bright(bare) > 60);
        }
    }
    assert!(
        lit * 4 > probed,
        "the game is too dark to prove anything: {lit} of {probed} probes lit"
    );

    for (side, xs) in [("battery", 8..120), ("clock", 600..712)] {
        let ink = (6..34)
            .flat_map(|y| xs.clone().map(move |x| (x, y)))
            .filter(|&(x, y)| bright(at(&top, x, y)) > 600)
            .count();
        assert!(
            ink > 20,
            "no {side} in the menu's corner: {ink} bright pixels"
        );
    }

    let row = quick_row_top(
        slot_ui::Canvas::FRAMED,
        QuickRow::Shader,
        &f.app().in_game_hidden(),
    ) as usize;
    let ink = (row..row + 40)
        .flat_map(|y| (64..400).map(move |x| (x, y)))
        .filter(|&(x, y)| bright(at(&screen, x, y)) > 600)
        .count();
    assert!(
        ink > 100,
        "no Shader label in the panel: {ink} bright pixels"
    );
    let band = |rows: std::ops::Range<usize>| {
        let n = rows.len() as u32;
        rows.map(|y| bright(at(&screen, 700, y))).sum::<u32>() / n
    };
    let mouth = OUT_H as usize - MOUTH_H as usize;
    let below = band(mouth - 17..mouth - 2);
    let above = band(panel - 23..panel - 8);
    assert!(
        below <= above,
        "the panel is not darker than the game above it: {below} under, {above} over"
    );
}

#[test]
fn the_brightness_rows_render_on_the_screen_page() {
    let Ok(surface) = HeadlessSurface::new() else {
        return;
    };
    let Ok(mut c) = Compositor::new(&surface) else {
        return;
    };
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    clocked(d.path());
    let mut f = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    f.upload_faces(&mut c);
    let mut input = Script(VecDeque::new());
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 4.0);
    tap(&mut f, &mut input, Btn::Menu);
    run_for(&mut f, &mut input, 0.5);
    for btn in [Btn::Down, Btn::A, Btn::A] {
        tap(&mut f, &mut input, btn);
    }
    while f.app().in_game_menu() != Some(QuickRow::PlayBrightness) {
        tap(&mut f, &mut input, Btn::Down);
    }
    run_for(&mut f, &mut input, 0.3);
    let hidden = f.app().in_game_hidden();
    for row in [
        QuickRow::PlayBrightness,
        QuickRow::PlayBlueLight,
        QuickRow::PlaySaturation,
        QuickRow::PlayContrast,
    ] {
        if f.app().in_game_menu() != Some(row) {
            tap(&mut f, &mut input, Btn::Down);
            run_for(&mut f, &mut input, 0.2);
        }
        assert_eq!(f.app().in_game_menu(), Some(row));
        let px = composed(&mut f, &mut c, &format!("screen-{row:?}"));
        let top = quick_row_top(slot_ui::Canvas::FRAMED, row, &hidden) as usize;
        let value = (top..top + 40)
            .flat_map(|y| (360..OUT_W as usize - 24).map(move |x| (x, y)))
            .filter(|&(x, y)| bright(at(&px, x, y)) > 600)
            .map(|(x, _)| x)
            .max()
            .expect("a row with no value");
        assert!(
            (679..=688).contains(&value),
            "{row:?}'s value ends at x {value}"
        );
    }
}

#[test]
fn deleting_a_state_asks_with_b_to_keep_and_x_to_delete() {
    let Ok(surface) = HeadlessSurface::new() else {
        return;
    };
    let Ok(mut c) = Compositor::new(&surface) else {
        return;
    };
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    clocked(d.path());
    let mut f = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    f.upload_faces(&mut c);
    let mut input = Script(VecDeque::new());
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 4.0);
    for ev in [
        RawEvent::Down(Btn::Select),
        RawEvent::Down(Btn::R1),
        RawEvent::Up(Btn::R1),
        RawEvent::Up(Btn::Select),
    ] {
        input.0.push_back(vec![ev]);
        f.advance(&mut input);
    }
    run_for(&mut f, &mut input, 0.5);
    tap(&mut f, &mut input, Btn::Menu);
    tap(&mut f, &mut input, Btn::Menu);
    run_for(&mut f, &mut input, 0.5);
    tap(&mut f, &mut input, Btn::Y);
    assert!(f.app().delete_prompt(), "Y did not ask before deleting");
    let px = composed(&mut f, &mut c, "delete-prompt");
    let lit = |ys: std::ops::Range<usize>, xs: std::ops::Range<usize>| {
        ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
            .filter(|&(x, y)| bright(at(&px, x, y)) > 600)
            .count()
    };
    assert!(
        lit(180..300, 100..620) > 300,
        "no question in the middle of the screen"
    );
    assert!(
        lit(0..150, 0..OUT_W as usize) == 0,
        "the game shows through the prompt"
    );
    assert!(lit(420..480, 0..240) > 50, "no Keep legend on the left");
    assert!(
        lit(420..480, 480..720) > 50,
        "no Delete legend on the right"
    );
}

#[test]
fn the_controls_page_renders() {
    let Ok(surface) = HeadlessSurface::new() else {
        return;
    };
    let Ok(mut c) = Compositor::new(&surface) else {
        return;
    };
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    clocked(d.path());
    let mut f = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    f.upload_faces(&mut c);
    let mut input = Script(VecDeque::new());
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 4.0);
    tap(&mut f, &mut input, Btn::Menu);
    run_for(&mut f, &mut input, 0.5);
    common::reach(
        &mut f,
        QuickRow::Settings,
        |f| f.app().in_game_menu(),
        |f| tap(f, &mut input, Btn::Down),
    );
    tap(&mut f, &mut input, Btn::A);
    common::reach(
        &mut f,
        QuickRow::PlayControls,
        |f| f.app().in_game_menu(),
        |f| tap(f, &mut input, Btn::Down),
    );
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 0.3);
    assert_eq!(f.app().in_game_menu(), Some(QuickRow::GameUp));
    composed(&mut f, &mut c, "controls");
    common::reach(
        &mut f,
        QuickRow::GameStart,
        |f| f.app().in_game_menu(),
        |f| tap(f, &mut input, Btn::Down),
    );
    run_for(&mut f, &mut input, 0.2);
    assert_eq!(f.app().in_game_menu(), Some(QuickRow::GameStart));
    composed(&mut f, &mut c, "controls-scrolled");
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 0.2);
    assert!(f.app().capturing());
    composed(&mut f, &mut c, "controls-waiting");
    input.0.push_back(vec![RawEvent::Down(Btn::Menu)]);
    f.advance(&mut input);
    tap(&mut f, &mut input, Btn::X);
    input.0.push_back(vec![RawEvent::Up(Btn::Menu)]);
    f.advance(&mut input);
    run_for(&mut f, &mut input, 0.2);
    assert!(!f.app().capturing());
    tap(&mut f, &mut input, Btn::Up);
    run_for(&mut f, &mut input, 0.2);
    composed(&mut f, &mut c, "controls-bound");
}

/// The Achievements page over a running game, with its own footer (Back, and Y Peek on a hidden
/// story milestone). With BADGES set (a folder of badge PNGs named 13409.png...) it shows them.
#[test]
fn the_achievements_page_renders_over_the_game() {
    use slot_ra::{Achievement, Kind};
    let Ok(surface) = HeadlessSurface::new() else {
        return;
    };
    let Ok(mut c) = Compositor::new(&surface) else {
        return;
    };
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    clocked(d.path());
    if let Ok(src) = std::env::var("BADGES") {
        let dir = d.path().join("Saves/RetroAchievements/badges");
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(&src).unwrap() {
            let p = e.unwrap().path();
            std::fs::copy(&p, dir.join(p.file_name().unwrap())).unwrap();
        }
    }
    let mut f = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    f.upload_faces(&mut c);
    let mut input = Script(VecDeque::new());
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 4.0);
    tap(&mut f, &mut input, Btn::Menu);
    run_for(&mut f, &mut input, 0.5);
    let a = |id: u32, t: &str, d: &str, points, kind, unlocked, rarity, measured| Achievement {
        id,
        title: t.into(),
        description: d.into(),
        points,
        kind,
        unlocked,
        unlock_time: if unlocked { i64::from(id) } else { 0 },
        badge: (13408 + id).to_string(),
        measured_percent: measured,
        rarity,
    };
    let rows = vec![
        a(
            1,
            "First Steps",
            "Leave the village and reach the first town",
            2,
            Kind::Progression,
            true,
            81.2,
            0.0,
        ),
        a(
            2,
            "Pocket Money",
            "Have 10,000 coins at once",
            5,
            Kind::Standard,
            true,
            34.0,
            0.0,
        ),
        a(
            3,
            "Into the Mountains",
            "Defeat the guardian of the northern pass",
            10,
            Kind::Progression,
            false,
            52.5,
            0.0,
        ),
        a(
            4,
            "Collector",
            "Find all 50 hidden figurines",
            25,
            Kind::Standard,
            false,
            4.3,
            38.0,
        ),
        a(
            5,
            "Don't Blink",
            "Win the race at the festival before it ends forever",
            10,
            Kind::Missable,
            false,
            12.8,
            0.0,
        ),
        a(
            6,
            "The End?",
            "See the credits",
            25,
            Kind::Win,
            false,
            10.9,
            0.0,
        ),
    ];
    let page = slot::ach_page::AchPage::new(
        "Sample".into(),
        rows,
        Some(d.path()),
        vec![
            "You've played 5h 01m · about 15 hours of story left".into(),
            "Beaten by 10.9% in 18h 16m · 100% by 0.9% in 27h 37m".into(),
        ],
        Some(slot_ui::AchTrail {
            main: 21.0,
            plus: Some(26.0),
            all: Some(33.0),
            played: 5.0,
            along: 6.0,
        }),
    );
    f.app_mut().show_achievements(page);
    run_for(&mut f, &mut input, 0.3);
    let top = composed(&mut f, &mut c, "achievements");
    // to the first locked story milestone (row 2: the two earned ones come first)
    while f.app().ach_selected().unwrap() < 2 {
        tap(&mut f, &mut input, Btn::Down);
    }
    assert_eq!(f.app().ach_selected(), Some(2));
    run_for(&mut f, &mut input, 0.3);
    let hidden = composed(&mut f, &mut c, "achievements-hidden");
    assert_ne!(top, hidden, "the cursor moved");
    tap(&mut f, &mut input, Btn::Y);
    run_for(&mut f, &mut input, 0.3);
    let peeked = composed(&mut f, &mut c, "achievements-peek");
    assert_ne!(hidden, peeked, "Y showed the hidden milestone");
    tap(&mut f, &mut input, Btn::B);
    run_for(&mut f, &mut input, 0.3);
    assert_eq!(
        f.app().in_game_menu(),
        Some(QuickRow::Achievements),
        "B goes back to the menu"
    );
}

/// "What now?" from the pause menu: the gold row, the three levels, and reporting a hint. The
/// memory is a made-up save two dungeons into the story.
#[test]
fn the_what_now_page_renders_over_the_game() {
    let Ok(surface) = HeadlessSurface::new() else {
        return;
    };
    let Ok(mut c) = Compositor::new(&surface) else {
        return;
    };
    let d = tmp_root_with_carts(&["Emerald", "Minish"]);
    clocked(d.path());
    let rom = common::rom_path(&d, "Minish");
    let mut bytes = std::fs::read(&rom).unwrap();
    bytes[0xac..0xb0].copy_from_slice(b"BZME");
    std::fs::write(&rom, bytes).unwrap();
    // two hours in, and on this same step since ten minutes in
    std::fs::write(
        d.path().join("Saves/play_log.txt"),
        "GBA/Minish\tseconds=7200\tsessions=2\n",
    )
    .unwrap();
    std::fs::write(
        d.path().join("Saves/guide_steps.txt"),
        "GBA\tMinish\tshoe-minish\t600\n",
    )
    .unwrap();
    std::fs::write(d.path().join("Saves/hltb.txt"), "GBA/Minish\tmain=15.5\n").unwrap();
    let mut f = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    f.upload_faces(&mut c);
    let mut input = Script(VecDeque::new());
    run_for(&mut f, &mut input, 0.5);
    if f.app().selected_stem() != Some("Minish") {
        tap(&mut f, &mut input, Btn::Right);
        run_for(&mut f, &mut input, 1.0);
    }
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 4.0);
    let tapped = f
        .app()
        .what_now()
        .expect("the game has a guide")
        .tap()
        .clone();
    for _ in 0..3 {
        tapped.put(common::minish_two_dungeons_in());
        run_for(&mut f, &mut input, 0.1);
    }
    let step = f.app().what_now().and_then(|w| w.step()).map(|s| &s.id[..]);
    assert_eq!(step, Some("shoe-minish"));
    tap(&mut f, &mut input, Btn::Menu);
    run_for(&mut f, &mut input, 0.5);
    assert_eq!(
        f.app().quick_value(QuickRow::WhatNow),
        Some(slot_ui::QuickValue::HintReady)
    );
    composed(&mut f, &mut c, "what-now-row");
    tap(&mut f, &mut input, Btn::Down);
    assert_eq!(f.app().in_game_menu(), Some(QuickRow::WhatNow));
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 0.3);
    let goal = composed(&mut f, &mut c, "what-now-goal");
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 0.3);
    let nudge = composed(&mut f, &mut c, "what-now-nudge");
    assert_ne!(goal, nudge, "A showed the nudge");
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 0.3);
    let steps = composed(&mut f, &mut c, "what-now-steps");
    assert_ne!(nudge, steps, "A again showed the steps");
    tap(&mut f, &mut input, Btn::Y);
    run_for(&mut f, &mut input, 0.3);
    composed(&mut f, &mut c, "what-now-reported");
    let report = std::fs::read_to_string(d.path().join("Saves/guide_reports.txt")).unwrap();
    assert!(report.contains("step shoe-minish"), "{report}");
    tap(&mut f, &mut input, Btn::B);
    run_for(&mut f, &mut input, 0.3);
    assert!(!f.app().what_now_open());
    assert_eq!(f.app().in_game_menu(), Some(QuickRow::WhatNow));
    // asked for already, so it isn't offered again
    assert_eq!(f.app().quick_value(QuickRow::WhatNow), None);
    composed(&mut f, &mut c, "what-now-row-after");
    tap(&mut f, &mut input, Btn::Menu);
    run_for(&mut f, &mut input, 0.3);

    // a long route in a dungeon: it scrolls, and the last step can be reached
    let mut deep = common::minish_two_dungeons_in();
    for bit in [0x55c, 0x5c0 + 0x2e, 0x260 + 0x1d, 0x4] {
        deep.0[1].1[0x25c + bit / 8] |= 1 << (bit % 8);
    }
    for bit in [4usize, 0x680 + 0x41] {
        deep.0[1].1[0x25c + bit / 8] |= 1 << (bit % 8);
    }
    for item in [0x13, 0x14, 0x15, 0x17, 0x42, 0x46, 4] {
        deep.0[1].1[0xf2 + item / 4] |= 1 << (item % 4 * 2);
    }
    for _ in 0..3 {
        tapped.put(deep.clone());
        run_for(&mut f, &mut input, 0.1);
    }
    let step = f.app().what_now().and_then(|w| w.step()).map(|s| &s.id[..]);
    assert_eq!(step, Some("pow-minish-key"));
    tap(&mut f, &mut input, Btn::Menu);
    run_for(&mut f, &mut input, 0.3);
    tap(&mut f, &mut input, Btn::Down);
    tap(&mut f, &mut input, Btn::A);
    tap(&mut f, &mut input, Btn::Down);
    tap(&mut f, &mut input, Btn::A);
    run_for(&mut f, &mut input, 0.3);
    composed(&mut f, &mut c, "what-now-long");
    for _ in 0..6 {
        tap(&mut f, &mut input, Btn::Down);
    }
    run_for(&mut f, &mut input, 0.3);
    composed(&mut f, &mut c, "what-now-long-end");
}

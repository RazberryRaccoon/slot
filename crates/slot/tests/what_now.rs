//! "Guide" over the real emulators, and how it keeps track of a step.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use slot::audio::{AudioSink, StubSink};
use slot::emu::{CoreState, EmuHandle, Speed};
use slot::what_now::{Level, StoryLine, Tap, WhatNow};
use slot_store::{walkthrough_for, Core, Walkthrough};

fn minish() -> &'static Walkthrough {
    walkthrough_for("BZME").unwrap()
}

/// A tiny GBA program that writes what a Minish Cap file in its first minutes looks like, to
/// the real addresses, then waits.
fn homebrew() -> Vec<u8> {
    let mut rom = common::gba_rom();
    rom[0..4].copy_from_slice(&0xea00_002e_u32.to_le_bytes()); // b 0xc0
    let writes: [(u32, u8); 4] = [
        (0x0300_1002, 2),    // playing
        (0x0200_2a41, 1),    // the file has begun
        (0x0200_2c9e, 0x20), // flag 0x15: sent out by the King
        (0x0200_2c9c, 0),
    ];
    let mut at = 0xc0;
    let mut put = |word: u32| {
        rom[at..at + 4].copy_from_slice(&word.to_le_bytes());
        at += 4;
    };
    for i in 0..writes.len() as u32 {
        // ldr r0, [table + 8 * i]; ldr r1, [table + 8 * i + 4]; strb r1, [r0]
        let pool = 0x200 + 8 * i;
        put(0xe59f_0000 | (pool - (0xc0 + 12 * i + 8)));
        put(0xe59f_1000 | (pool + 4 - (0xc0 + 12 * i + 12)));
        put(0xe5c0_1000);
    }
    put(0xeaff_fffe); // b .
    for (i, (addr, value)) in writes.iter().enumerate() {
        rom[0x200 + 8 * i..][..4].copy_from_slice(&addr.to_le_bytes());
        rom[0x204 + 8 * i..][..4].copy_from_slice(&u32::from(*value).to_le_bytes());
    }
    rom
}

#[test]
fn both_gba_emulators_show_the_guide_the_right_memory() {
    let _g = common::core_lock();
    for core in [Core::Mgba, Core::Gpsp] {
        let dylib = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../vendor")
            .join(slot::core::dylib_name(core));
        if !dylib.exists() {
            eprintln!("no {} on this host, skipping", core.as_str());
            continue;
        }
        let d = common::tmp_root_with_carts(&["Minish"]);
        let rom = common::rom_path(&d, "Minish");
        std::fs::write(&rom, homebrew()).unwrap();
        let emu = EmuHandle::spawn(
            slot::core::open_core_for(d.path(), core, "auto", false, &[dylib]),
            rom,
            StubSink::new().ring(),
            None,
            None,
        );
        let tap = Tap::new(minish());
        emu.watch_memory(5, tap.clone());
        emu.set_speed(Speed::Normal);
        let mut now = WhatNow::new(minish(), tap, None, "GBA", "Minish");
        let deadline = Instant::now() + Duration::from_secs(20);
        while now.step().is_none_or(|s| s.id != "ezlo") {
            assert_ne!(emu.state(), CoreState::Failed, "{}", core.as_str());
            assert!(
                Instant::now() < deadline,
                "{}: still at {:?}",
                core.as_str(),
                now.step().map(|s| &s.id)
            );
            std::thread::sleep(Duration::from_millis(20));
            now.tick(60);
        }
    }
}

fn following(root: Option<&std::path::Path>) -> (WhatNow, Arc<Tap>) {
    let tap = Tap::new(minish());
    let now = WhatNow::new(minish(), tap.clone(), root, "GBA", "Minish");
    (now, tap)
}

fn look(now: &mut WhatNow, tap: &Tap, m: &slot_store::Snapshot, secs: u64) {
    for _ in 0..2 {
        tap.put(m.clone());
        now.tick(secs);
    }
}

#[test]
fn one_odd_look_changes_nothing() {
    let (mut now, tap) = following(None);
    tap.put(common::minish_two_dungeons_in());
    now.tick(100);
    assert!(now.step().is_none(), "a single look isn't believed yet");
    tap.put(common::minish_two_dungeons_in());
    now.tick(100);
    assert_eq!(now.step().unwrap().id, "shoe-minish");
}

#[test]
fn a_hint_is_ready_after_a_long_while_on_one_step() {
    let (mut now, tap) = following(None);
    let there = common::minish_two_dungeons_in();
    look(&mut now, &tap, &there, 1000);
    assert!(!now.hint_ready(1000 + 44 * 60));
    assert!(now.hint_ready(1000 + 46 * 60));
    // back at the title screen nothing is ready; carrying on keeps the same clock
    let mut title = there.clone();
    title.0[0].1[2] = 0;
    look(&mut now, &tap, &title, 2000);
    assert!(now.step().is_none() && !now.hint_ready(1000 + 46 * 60));
    look(&mut now, &tap, &there, 2100);
    assert!(now.hint_ready(1000 + 46 * 60));
    // and once you've looked it stops asking
    now.open(StoryLine::default());
    assert!(now.show());
    assert_eq!(now.level(), Level::Nudge);
    assert!(!now.hint_ready(1000 + 46 * 60));
}

#[test]
fn a_new_step_starts_over_and_the_card_remembers_it() {
    let d = common::tmp_root_with_carts(&["Minish"]);
    let (mut now, tap) = following(Some(d.path()));
    let mut there = common::minish_two_dungeons_in();
    look(&mut now, &tap, &there, 500);
    now.open(StoryLine::default());
    now.show();
    there.0[1].1[0x25c + 0x28f / 8] |= 1 << (0x28f % 8); // the Minish on Rem's desk
    look(&mut now, &tap, &there, 900);
    assert_eq!(now.step().unwrap().id, "ranch-key");
    assert_eq!(now.level(), Level::Goal, "the next hint isn't given away");
    let deadline = Instant::now() + Duration::from_secs(5);
    while slot_store::read_guide_step(d.path(), "GBA", "Minish")
        .is_none_or(|s| s.step != "ranch-key")
    {
        assert!(Instant::now() < deadline, "never written to the card");
        std::thread::sleep(Duration::from_millis(10));
    }
    let (mut again, tap) = following(Some(d.path()));
    look(&mut again, &tap, &there, 900 + 60 * 60);
    assert!(
        again.hint_ready(900 + 60 * 60),
        "the clock ran on from last time"
    );
}

#[test]
fn the_story_line_never_says_done_too_soon() {
    let l = StoryLine::new(0.999, String::new(), Some(0.66));
    assert_eq!(l.through, "99% through the story");
    assert_eq!(
        l.next.unwrap(),
        "Next story milestone: usually about 40 min from here"
    );
    assert_eq!(
        StoryLine::new(1.0, String::new(), None).through,
        "Story finished"
    );
}

/// Mother 1+2, a step into each game: whichever runs, that one's guide answers.
#[test]
fn a_cartridge_with_two_games_follows_the_one_you_play() {
    let guide = walkthrough_for("A2UJ").unwrap();
    let tap = Tap::new(guide);
    let mut now = WhatNow::new(guide, tap.clone(), None, "GBA", "Mother");
    let playing = |game: u8| {
        let mut m1 = vec![0u8; 0x20];
        m1[0xF0 / 8] = 1; // the doll's melody
        let mut m2 = vec![0u8; 0x80];
        m2[0x68 / 8] = 1; // Buzz Buzz
        slot_store::Snapshot(vec![
            (0x7C, vec![9]),
            (0xB8, vec![1]),
            (0x384, vec![game]),
            (0x1B10, vec![1]),
            (0x1FC8, m2),
            (0x3390, m1),
        ])
    };
    look(&mut now, &tap, &playing(2), 60);
    assert_eq!(now.step().unwrap().id, "m1-basement");
    look(&mut now, &tap, &playing(0), 60);
    assert!(now.step().is_none(), "back at the menu");
    // both are on their second step: the same number, not the same step
    look(&mut now, &tap, &playing(2), 60);
    look(&mut now, &tap, &playing(1), 60);
    assert_eq!(now.step().unwrap().id, "m2-frank");
    assert!(now.one_of_several());
}

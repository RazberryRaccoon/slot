//! Play time: counted only while the game runs, written to `Saves/play_log.txt`.

mod common;

use common::{app_playing_in, tmp_root_with_carts};
use slot_store::{read_play_log, Platform};

fn play(a: &mut slot::app::App, secs: f32, playing: bool) {
    let frames = (secs * 60.0) as usize;
    for _ in 0..frames {
        a.tick_play(1.0 / 60.0, playing);
    }
}

#[test]
fn a_minute_of_play_is_written_to_the_card() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    play(&mut a, 61.0, true);
    let r = read_play_log(d.path()).record(Platform::Gba, "Emerald");
    assert!((59..=61).contains(&r.seconds), "{r:?}");
    assert!(r.last.is_some() && r.first.is_some());
    assert!(r.months.values().sum::<u64>() == r.seconds);
}

#[test]
fn pausing_writes_what_was_played_and_stops_the_clock() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    play(&mut a, 20.0, true);
    play(&mut a, 300.0, false);
    let r = read_play_log(d.path()).record(Platform::Gba, "Emerald");
    assert!((19..=20).contains(&r.seconds), "{r:?}");
}

#[test]
fn a_long_stall_is_not_play() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.tick_play(3_600.0, true);
    a.tick_play(0.5, true);
    a.tick_play(0.0, false);
    assert!(
        read_play_log(d.path())
            .record(Platform::Gba, "Emerald")
            .seconds
            == 0
    );
}

#[test]
fn play_already_on_the_card_is_added_to() {
    let d = tmp_root_with_carts(&["Emerald"]);
    std::fs::create_dir_all(d.path().join("Saves")).unwrap();
    std::fs::write(
        d.path().join("Saves/play_log.txt"),
        "GBA/Emerald\tseconds=7200\telsewhere=600\n",
    )
    .unwrap();
    let mut a = app_playing_in(d.path(), "Emerald");
    play(&mut a, 10.0, true);
    a.tick_play(0.0, false);
    let r = read_play_log(d.path()).record(Platform::Gba, "Emerald");
    assert!((7209..=7210).contains(&r.seconds), "{r:?}");
    assert_eq!(r.elsewhere, 600);
    assert_eq!(a.play_record(Platform::Gba, "Emerald").seconds, r.seconds);
}

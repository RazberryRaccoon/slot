//! The card in these tests takes 400 ms over every write, like a real one on a bad day. Nothing
//! the player does may wait for it: the picture and the game's sound would stop for as long.

mod common;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::{app_playing_in, boot, tmp_root_with_carts};
use slot::app::{App, Phase};
use slot_input::{Action, Btn};
use slot_store::{read_slot_state, Core, Platform, StateRing, SLOW_CARD_MS, WRITE_AT_ONCE};
use slot_ui::Toast;

/// Well under one slow write, well over a busy test machine's hiccup.
const NOTICED: Duration = Duration::from_millis(200);

fn slow() {
    WRITE_AT_ONCE.store(false, Ordering::Relaxed);
    SLOW_CARD_MS.store(400, Ordering::Relaxed);
}

fn quick(what: &str, f: impl FnOnce()) {
    let began = Instant::now();
    f();
    let took = began.elapsed();
    assert!(took < NOTICED, "{what} held the picture up for {took:?}");
}

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

#[test]
fn the_shelf_never_waits_for_the_card() {
    let d = tmp_root_with_carts(&["Emerald", "Ruby", "Sapphire"]);
    let mut a = boot(d.path());
    slow();
    quick("a favorite", || a.apply(Action::Favorite));
    quick("another shelf", || press(&mut a, Btn::Down));
    quick("and another", || press(&mut a, Btn::Up));
    quick("a frame", || a.update(0.016));
    a.settle_saves();
    assert_eq!(read_slot_state(d.path()).favorites.len(), 1);
}

#[test]
fn play_time_is_counted_without_a_hitch() {
    let d = tmp_root_with_carts(&["Emerald", "Ruby"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.settle_all();
    slow();
    let mut worst = Duration::ZERO;
    for _ in 0..(125 * 10) {
        let began = Instant::now();
        a.update(0.1);
        a.tick_play(0.1, true);
        worst = worst.max(began.elapsed());
    }
    assert!(worst < NOTICED, "a frame of play took {worst:?}");
    a.settle_all();
    let secs = slot_store::read_play_log(d.path())
        .record(Platform::Gba, "Emerald")
        .total();
    assert!((124..=126).contains(&secs), "counted {secs}");
}

#[test]
fn closing_a_game_starts_at_once_and_still_saves_it() {
    let d = tmp_root_with_carts(&["Emerald", "Ruby"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.tick_play(0.9, true);
    a.tick_play(0.9, true);
    slow();
    // a setting just changed, so a write is already on its way
    a.apply(Action::BrightnessUp);
    quick("closing", || a.apply(Action::Eject));
    assert!(
        matches!(a.phase(), Phase::Ejecting { .. }),
        "{:?}",
        a.phase()
    );
    let lit = a.screen_power();
    quick("the first frame", || {
        a.update(0.016);
        a.tick_play(0.016, false);
    });
    let dimmer = a.screen_power();
    assert!(dimmer < lit && dimmer > 0.5, "from {lit} to {dimmer}");
    for _ in 0..120 {
        quick("a frame of it", || a.update(0.016));
    }
    assert!(matches!(a.phase(), Phase::Shelf));
    a.settle_all();
    assert_eq!(read_slot_state(d.path()).cart, None);
    let ring = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
    assert!(ring.read_resume().unwrap().is_some(), "the resume state");
}

#[test]
fn saving_a_state_never_stops_the_game_and_says_so_once_its_down() {
    let d = tmp_root_with_carts(&["Emerald", "Ruby"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    slow();
    let states = || {
        StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
            .list()
            .unwrap()
            .len()
    };
    quick("saving a state", || a.apply(Action::SaveState));
    a.update(0.016);
    assert_ne!(a.toast(), Some(Toast::StateSaved), "not before it's true");
    let until = Instant::now() + Duration::from_secs(5);
    while a.toast() != Some(Toast::StateSaved) && Instant::now() < until {
        quick("a frame", || a.update(0.016));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(a.toast(), Some(Toast::StateSaved));
    assert_eq!(states(), 1);
    assert!(a.undo_available(a.now()));
}

#[test]
fn undo_right_after_a_save_takes_that_save_back_and_not_an_older_one() {
    let d = tmp_root_with_carts(&["Emerald", "Ruby"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    let stamps = || -> Vec<String> {
        StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
            .list()
            .unwrap()
            .into_iter()
            .map(|e| e.stamp)
            .collect()
    };
    a.apply(Action::SaveState);
    let first = stamps();
    assert_eq!(first.len(), 1);
    slow();
    a.apply(Action::SaveState);
    let now = a.now();
    a.undo(now);
    assert_eq!(
        stamps(),
        first,
        "the newer one is gone, the older one stays"
    );
}

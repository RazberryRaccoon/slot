//! Each button sound is heard for what it's meant for, and a press that does nothing is silent.
mod common;

use common::{app_playing_in, tmp_root_with_carts};
use slot::app::{App, Phase};
use slot::audio::UiSound;
use slot_input::{Action, Btn};
use slot_store::{write_slot_state, MusicPick, SlotState, SoundPack};
use slot_ui::{QuickRow, QuickValue};

fn press(a: &mut App, btn: Btn) -> Option<UiSound> {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
    let heard = a.take_ui_sound();
    a.update(0.4);
    a.take_ui_sound();
    heard
}

fn shelf(stems: &[&str]) -> (tempfile::TempDir, App) {
    let d = tmp_root_with_carts(stems);
    let state = SlotState {
        clock_set: true,
        ..Default::default()
    };
    write_slot_state(d.path(), &state).unwrap();
    let mut a = App::boot(d.path());
    a.update(0.1);
    a.take_ui_sound();
    (d, a)
}

fn open_at(a: &mut App, row: QuickRow) {
    for _ in 0..40 {
        if a.quick_menu() == Some(row) {
            return;
        }
        press(a, Btn::Down);
    }
    panic!("never reached {row:?}");
}

#[test]
fn the_shelf_ticks_for_a_step_and_flicks_for_a_letter() {
    let (_d, mut a) = shelf(&["Advance", "Astro", "Boktai", "Castle", "Drill"]);
    assert_eq!(press(&mut a, Btn::Right), Some(UiSound::Move));
    assert_eq!(press(&mut a, Btn::Left), Some(UiSound::Move));
    assert_eq!(press(&mut a, Btn::Down), Some(UiSound::Jump));
}

#[test]
fn a_cart_going_in_keeps_its_own_sound() {
    let (_d, mut a) = shelf(&["Advance", "Boktai"]);
    assert_eq!(press(&mut a, Btn::A), None);
    assert!(matches!(
        a.phase(),
        Phase::Inserting { .. } | Phase::Playing { .. }
    ));
}

#[test]
fn turning_a_cart_over_and_back_sounds() {
    let (_d, mut a) = shelf(&["Advance", "Boktai"]);
    assert_eq!(press(&mut a, Btn::B), Some(UiSound::Flip));
    assert!(a.cart_turned());
    assert_eq!(press(&mut a, Btn::B), Some(UiSound::FlipBack));
}

#[test]
fn menus_open_step_change_and_close() {
    let (_d, mut a) = shelf(&["Advance", "Boktai"]);
    a.apply(Action::QuickMenu);
    assert_eq!(a.take_ui_sound(), Some(UiSound::Open));
    assert_eq!(press(&mut a, Btn::Down), Some(UiSound::Move));
    open_at(&mut a, QuickRow::Sound);
    assert_eq!(press(&mut a, Btn::A), Some(UiSound::Open));
    open_at(&mut a, QuickRow::ButtonSounds);
    assert_eq!(
        a.quick_value(QuickRow::ButtonSounds),
        Some(QuickValue::Classic)
    );
    assert_eq!(press(&mut a, Btn::Right), Some(UiSound::Change));
    assert_eq!(a.ui_sounds().0, SoundPack::Wood);
    assert_eq!(press(&mut a, Btn::B), Some(UiSound::Back));
    assert_eq!(a.quick_menu(), Some(QuickRow::Sound));
    assert_eq!(press(&mut a, Btn::B), Some(UiSound::Back));
    assert!(matches!(a.phase(), Phase::Shelf));
}

#[test]
fn a_game_s_own_buttons_are_never_heard_but_its_pause_menu_is() {
    let d = tmp_root_with_carts(&["Advance"]);
    let mut a = app_playing_in(d.path(), "Advance");
    a.take_ui_sound();
    for btn in [Btn::A, Btn::B, Btn::Up, Btn::Start] {
        assert_eq!(press(&mut a, btn), None, "{btn:?}");
    }
    a.apply(Action::QuickMenu);
    assert!(a.in_game_menu().is_some());
    assert_eq!(a.take_ui_sound(), Some(UiSound::Open));
    assert_eq!(press(&mut a, Btn::Down), Some(UiSound::Move));
    assert_eq!(press(&mut a, Btn::B), Some(UiSound::Back));
}

#[test]
fn menu_music_belongs_to_the_shelf_and_rests_when_nobody_is_there() {
    let (d, mut a) = shelf(&["Advance", "Boktai"]);
    assert!(a.music_gain() > 0.0);
    a.update(6.0 * 60.0);
    assert_eq!(a.music_gain(), 0.0, "five quiet minutes");
    press(&mut a, Btn::Right);
    assert!(a.music_gain() > 0.0);
    a.apply(Action::LidClose);
    assert_eq!(a.music_gain(), 0.0, "lid shut");
    a.apply(Action::LidOpen);
    assert_eq!(a.take_ui_sound(), None);
    press(&mut a, Btn::A);
    assert_eq!(a.music_gain(), 0.0, "a cart is in");
    drop(a);
    let playing = app_playing_in(d.path(), "Advance");
    assert_eq!(playing.music_gain(), 0.0);
}

#[test]
fn the_music_row_goes_through_the_songs_in_the_folder_and_is_remembered() {
    let (d, mut a) = shelf(&["Advance", "Boktai"]);
    assert_eq!(a.music_text(0), "No Songs");
    let long = "A Song With Quite A Long Name Indeed.mp3";
    for name in [long, "._hidden.mp3"] {
        std::fs::write(d.path().join("Music").join(name), b"x").unwrap();
    }
    a.apply(Action::QuickMenu);
    open_at(&mut a, QuickRow::Sound);
    press(&mut a, Btn::A);
    assert_eq!(a.quick_menu(), Some(QuickRow::MenuMusic));
    assert_eq!(a.music_text(1), "Shuffle");
    press(&mut a, Btn::Right);
    assert_eq!(a.music_pick(), &MusicPick::Song(long.into()));
    assert_eq!(a.music_text(1), "A Song With Quite A L...");
    let saved = slot_store::read_slot_state(d.path());
    assert_eq!(saved.menu_music, MusicPick::Song(long.into()));
    press(&mut a, Btn::Right);
    assert_eq!(a.music_text(1), "Off");
}

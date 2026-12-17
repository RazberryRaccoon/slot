//! The gold "Guide Inside" seal: only on games slot has a guide for, and only while guides are on.
mod common;

use common::tmp_root_with_carts;
use slot::app::App;
use slot_gfx::{Draw, TexId};
use slot_input::{Action, Btn};
use slot_store::{write_slot_state, SlotState};
use slot_ui::QuickRow;

const SEAL: TexId = TexId::from_raw(9_999);

fn rom(dir: &std::path::Path, stem: &str, code: &str) {
    let path = dir.join("Games/GBA").join(format!("{stem}.gba"));
    let mut bytes = vec![0u8; 0x200];
    bytes[0xac..0xb0].copy_from_slice(code.as_bytes());
    bytes[0xb2] = 0x96;
    std::fs::write(path, bytes).unwrap();
}

fn shelf(what_now: bool) -> (tempfile::TempDir, App) {
    let d = tmp_root_with_carts(&["Ages of Gold", "Boring"]);
    rom(d.path(), "Ages of Gold", "AGSE");
    rom(d.path(), "Boring", "ZZZE");
    let state = SlotState {
        clock_set: true,
        what_now,
        ..Default::default()
    };
    write_slot_state(d.path(), &state).unwrap();
    let mut a = App::boot(d.path());
    // what drawing each cart's face does on the console
    for stem in ["Ages of Gold", "Boring"] {
        slot_store::header_index::gba_code(&d.path().join("Games/GBA").join(format!("{stem}.gba")));
    }
    a.set_seal_face(SEAL);
    a.update(0.1);
    (d, a)
}

fn seals(a: &App) -> usize {
    let mut out = Vec::new();
    a.draw(&mut out);
    out.iter()
        .filter(|d| match d {
            Draw::Tex { tex, .. } | Draw::Quad { tex, .. } => *tex == SEAL,
            _ => false,
        })
        .count()
}

#[test]
fn only_the_game_with_a_guide_wears_the_seal_and_it_rides_into_the_slot() {
    let (_d, mut a) = shelf(true);
    assert_eq!(a.selected_stem(), Some("Ages of Gold"));
    assert_eq!(seals(&a), 1);
    a.apply(Action::GbaDown(Btn::A));
    a.apply(Action::GbaUp(Btn::A));
    for _ in 0..4 {
        a.update(0.05);
        assert_eq!(seals(&a), 1, "on its way in");
    }
}

#[test]
fn turning_guides_off_takes_the_seals_off_at_once() {
    let (_d, mut a) = shelf(true);
    assert_eq!(seals(&a), 1);
    a.apply(Action::QuickMenu);
    for row in [QuickRow::Game, QuickRow::Hints] {
        while a.quick_menu() != Some(row) {
            a.apply(Action::GbaDown(Btn::Down));
        }
        if row == QuickRow::Game {
            a.apply(Action::GbaDown(Btn::A));
        }
    }
    a.apply(Action::GbaDown(Btn::Right));
    assert!(!a.hints_on());
    a.apply(Action::GbaDown(Btn::B));
    a.apply(Action::GbaDown(Btn::B));
    a.update(0.1);
    assert_eq!(seals(&a), 0);
    let (_d, off) = shelf(false);
    assert_eq!(seals(&off), 0);
}

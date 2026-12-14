mod common;

use common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::{App, Phase};
use slot_input::{Action, Btn};
use slot_store::{write_slot_state, SlotState};
use tempfile::TempDir;

fn on_shelf() -> (TempDir, App) {
    let d = tmp_root_with_carts(&["Minish", "Other"]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..SlotState::default()
        },
    )
    .unwrap();
    let saves = d.path().join("Saves");
    std::fs::create_dir_all(&saves).unwrap();
    std::fs::write(
        saves.join("hltb.txt"),
        "GBA/Minish\tmain=15.5\tplus=19.2\tall=25\tname=The Legend of Zelda: The Minish Cap\n",
    )
    .unwrap();
    std::fs::write(
        saves.join("gameinfo.txt"),
        "GBA/Minish\tdeveloper=Flagship\tpublisher=Nintendo\treleased=2004-11-04\tgenre=Action-adventure\n",
    )
    .unwrap();
    let first = CLOCK_IS_SET as u64 - 86_400;
    std::fs::write(
        saves.join("play_log.txt"),
        format!(
            "GBA/Minish\tseconds=60\telsewhere=18000\tfirst={first}\tlast={first}\tsessions=1\n"
        ),
    )
    .unwrap();
    let (a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf));
    (d, a)
}

#[test]
fn the_report_says_who_made_it_and_how_far_along_you_are() {
    let (_d, a) = on_shelf();
    let cart = a.selected_cart().unwrap().clone();
    let r = a.play_report(&cart);
    assert_eq!(r.title, "The Legend of Zelda: The Minish Cap");
    assert_eq!(r.system, "Game Boy Advance");
    let details: Vec<(&str, &str)> = r
        .details
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        details,
        [
            ("Developer", "Flagship"),
            ("Publisher", "Nintendo"),
            ("Released", "Nov 2004"),
            ("Genre", "Action-adventure"),
        ]
    );
    assert_eq!(r.total, "5h 01m");
    assert!(r
        .rows
        .iter()
        .any(|(k, v)| k == "Before slot" && v == "5h 00m"));
    assert!(r.rows.iter().any(|(k, v)| k == "On this slot" && v == "1m"));
    let t = r.trail.unwrap();
    assert_eq!(t.left, "10 hrs of story left");
    assert_eq!(t.progress, "About a third of the way");
    assert_eq!(t.mood, "A few weeks of evenings");
    assert_eq!(r.months.len(), 6);
    assert!(r.printed.unwrap().starts_with("Printed "));
}

#[test]
fn a_on_the_back_prints_and_b_puts_it_away() {
    let (_d, mut a) = on_shelf();
    a.apply(Action::GbaDown(Btn::B));
    a.apply(Action::GbaUp(Btn::B));
    assert!(a.cart_turned());
    a.apply(Action::GbaDown(Btn::A));
    a.apply(Action::GbaUp(Btn::A));
    assert!(a.report_open());
    // the d-pad scrolls the receipt; it doesn't move the shelf
    a.apply(Action::GbaDown(Btn::Down));
    a.apply(Action::GbaUp(Btn::Down));
    assert!(a.report_open());
    a.apply(Action::GbaDown(Btn::B));
    a.apply(Action::GbaUp(Btn::B));
    let now = a.now();
    a.tick_ms(now + 16);
    assert!(!a.report_open());
    assert!(
        a.cart_turned(),
        "putting the receipt away leaves the cart turned over"
    );
}

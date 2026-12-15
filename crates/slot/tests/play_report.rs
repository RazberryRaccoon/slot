mod common;

use common::{app_booting_at, app_playing_in, tmp_root_with_carts, CLOCK_IS_SET};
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

/// Minish Cap's set as the card caches it: 24 progression + 1 win, plus 10 others; 8 reached.
fn with_achievements(root: &std::path::Path) {
    let hash = "0123456789abcdef0123456789abcdef";
    std::fs::create_dir_all(root.join("Saves/RetroAchievements")).unwrap();
    std::fs::write(
        root.join(slot::achievements::HASHES),
        format!("GBA/Minish\t{hash}\t-\n"),
    )
    .unwrap();
    let mut list = Vec::new();
    for id in 1..=35u32 {
        let kind = match id {
            1..=24 => "progression",
            25 => "win_condition",
            _ => "",
        };
        list.push(
            serde_json::json!({"ID": id, "Flags": 3, "Points": 5, "Type": kind,
            "Title": format!("A{id}"), "Description": ""}),
        );
    }
    let sets = serde_json::json!({"GameId": 1835, "Title": "Minish Cap",
        "Sets": [{"Type": "core", "Achievements": list}]});
    let store = slot_ra::Store::on_card(root);
    store.cache(&format!("sets_{hash}"), sets.to_string().as_bytes());
    // 8 milestones and 4 other achievements
    store.set_server_unlocks(1835, &[1, 2, 3, 4, 5, 6, 7, 8, 26, 27, 28, 29]);
}

#[test]
fn story_milestones_show_on_the_receipt_and_the_cart_back() {
    let (d, _) = on_shelf();
    with_achievements(d.path());
    let (a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    let cart = a.selected_cart().unwrap().clone();
    let r = a.play_report(&cart);
    let t = r.trail.unwrap();
    // no typical times or rarity in this set: milestones count as evenly spread
    assert!((t.along - t.main * 8.0 / 25.0).abs() < 0.01, "{}", t.along);
    assert_eq!(t.progress, "8 of 25 story milestones");
    assert_eq!(t.left, "10 hrs of story left");
    let list = r.achievements.unwrap();
    assert_eq!(list.summary, "12 of 35 earned");
    assert_eq!(list.points, "60 of 175 points");
    assert_eq!(list.story.len(), 25);
    assert_eq!(list.story.iter().filter(|s| s.1).count(), 8);
    assert_eq!(list.earned, ["A26", "A27", "A28", "A29"]);
    assert_eq!(list.notes, ["6 more to find"]);
    let back = a.back_info(&cart);
    assert_eq!(back.achievements, Some((12, 35)));
    assert_eq!(back.note, "10 hrs of story left");
    assert_eq!(
        back.ruler.unwrap().along,
        t.along,
        "the cart back and the receipt agree"
    );
}

#[test]
fn the_in_game_menu_counts_milestones_too() {
    let (d, _) = on_shelf();
    with_achievements(d.path());
    let mut a = app_playing_in(d.path(), "Minish");
    a.apply(slot_input::Action::QuickMenu);
    let line = a.play_note_text().unwrap();
    assert_eq!(line, "5h 01m played · 8 of 25 milestones · 10 hrs left");
}

//! The guides slot ships with: they parse, read well, and follow a real playthrough's marks.

use slot_store::{walkthrough_for, walkthroughs, Snapshot, Spot, Walkthrough};

fn minish() -> &'static Walkthrough {
    walkthrough_for("BZME").expect("The Minish Cap has a guide")
}

/// The Minish Cap's memory while playing, with these event flags ("bank", "flag") and items.
fn playing(flags: &[(usize, u32)], items: &[u32]) -> Snapshot {
    const BANKS: [u32; 11] = [
        0, 0x100, 0x200, 0x300, 0x400, 0x500, 0x5C0, 0x680, 0x740, 0x800, 0x8C0,
    ];
    let mut save = vec![0u8; 0x4B4];
    save[1] = 1;
    for (bank, flag) in flags {
        let bit = BANKS[*bank] + flag;
        save[0x25C + (bit / 8) as usize] |= 1 << (bit % 8);
    }
    for i in items {
        save[0xF2 + (i / 4) as usize] |= 1 << (i % 4 * 2);
    }
    let mut main = vec![0u8; 16];
    main[2] = 2;
    Snapshot(vec![(0x1000, main), (0xAA40, save)])
}

fn at(w: &Walkthrough, m: &Snapshot) -> String {
    match w.spot(m) {
        Spot::Step(i) => w.steps[i].id.clone(),
        other => format!("{other:?}"),
    }
}

#[test]
fn every_guide_parses() {
    assert_eq!(walkthroughs().len(), 30);
    assert!(walkthrough_for("AWRE").is_none());
}

#[test]
fn hints_are_short_enough_to_read_on_the_handheld() {
    for w in walkthroughs() {
        for s in &w.steps {
            assert!(s.goal.len() <= 110, "{}: goal", s.id);
            assert!(s.nudge.len() <= 190, "{}: nudge", s.id);
            assert!(s.got.len() <= 48, "{}: got", s.id);
            assert!(s.place.len() <= 24, "{}: place", s.id);
            assert!((1..=7).contains(&s.route.len()), "{}: route", s.id);
            for line in &s.route {
                assert!(line.len() <= 230, "{}: {line}", s.id);
            }
            for t in s.route.iter().chain([&s.goal, &s.nudge, &s.got]) {
                assert!(t.is_ascii(), "{}: {t}", s.id);
            }
        }
    }
}

#[test]
fn a_new_file_starts_at_the_festival_and_the_title_screen_has_no_step() {
    let w = minish();
    assert_eq!(at(w, &playing(&[], &[])), "festival");
    let mut title = playing(&[], &[]);
    title.0[0].1[2] = 0;
    assert_eq!(w.spot(&title), Spot::NotPlaying);
}

/// Two dungeons in, the sword has two elements, the King's been seen, Rem is asleep.
#[test]
fn two_dungeons_in_the_shoemaker_comes_next() {
    let flags = [
        (0, 0x15),
        (0, 0x14),
        (0, 2),
        (0, 3),
        (0, 0x1e),
        (1, 0x9c),
        (2, 0x61),
        (2, 0x7e),
    ];
    let items = [1, 2, 3, 7, 0x11, 0x12, 0x40, 0x41, 0x44, 0x48];
    assert_eq!(at(minish(), &playing(&flags, &items)), "shoe-minish");
}

#[test]
fn castle_towers_can_be_done_in_any_order() {
    let w = minish();
    let darknut = (10, 0x48);
    assert_eq!(at(w, &playing(&[darknut], &[6])), "dhc-key-nw");
    assert_eq!(at(w, &playing(&[darknut, (10, 0x41)], &[6])), "dhc-key-nw");
    let three = [darknut, (10, 0x3e), (10, 0x3f), (10, 0x41)];
    assert_eq!(at(w, &playing(&three, &[6])), "dhc-key-sw");
    assert_eq!(w.spot(&playing(&[(0, 0x55)], &[6])), Spot::Finished);
}

/// Where a real Minish Cap save stands: WHAT_NOW_SAVE=path (8 KB, as slot keeps it).
/// Run with --no-capture to read the answer.
#[test]
fn a_save_from_the_card_has_a_step() {
    let Ok(path) = std::env::var("WHAT_NOW_SAVE") else {
        return;
    };
    let mut sav = std::fs::read(path).unwrap();
    // the cartridge's memory keeps each eight bytes back to front
    sav.chunks_mut(8).for_each(<[u8]>::reverse);
    let mut main = vec![0u8; 16];
    main[2] = 2;
    let m = Snapshot(vec![
        (0x1000, main),
        (0xAA40, sav[0x80..0x80 + 0x4B4].to_vec()),
    ]);
    println!("last: {:?}", minish().last_done(&m).map(|s| &s.got));
    println!("now: {}", at(minish(), &m));
    assert_ne!(minish().spot(&m), Spot::NotPlaying);
}

/// Metroid Fusion in play with its story counter at `n`.
fn fusion(n: u8) -> Snapshot {
    Snapshot(vec![(0x0B87, vec![n]), (0x0BDE, vec![1])])
}

#[test]
fn fusion_follows_the_games_own_story_counter() {
    let w = walkthrough_for("AMTE").expect("Metroid Fusion has a guide");
    for (n, step) in [
        (0, "quarantine"),
        (2, "missiles"),
        (8, "morph-ball"),
        (15, "stabilizers"),
        (29, "water-level"),
        (59, "boiler"),
        (81, "level-4"),
        (108, "escape"),
    ] {
        assert_eq!(at(w, &fusion(n)), step, "counter {n}");
    }
    assert_eq!(w.spot(&fusion(109)), Spot::Finished);
    let mut title = fusion(40);
    title.0[1].1[0] = 0;
    assert_eq!(w.spot(&title), Spot::NotPlaying);
}

/// Zero Mission in play with these upgrades and events.
fn zero(beam: u8, suit: u8, missiles: u8, events: &[u32]) -> Snapshot {
    let mut ev = vec![0u8; 10];
    for e in events {
        ev[(e / 8) as usize] |= 1 << (e % 8);
    }
    let mut mem = vec![0u8; 16];
    (mem[0], mem[10], mem[12]) = (missiles, beam, suit);
    Snapshot(vec![(0x0C70, vec![4]), (0x1532, mem), (0x3FE00, ev)])
}

#[test]
fn zero_mission_follows_upgrades_and_bosses() {
    let w = walkthrough_for("BMXE").expect("Zero Mission has a guide");
    assert_eq!(at(w, &zero(0, 0, 0, &[])), "morph-ball");
    assert_eq!(at(w, &zero(0, 0x40, 0, &[])), "long-beam");
    assert_eq!(at(w, &zero(0x91, 0x40, 5, &[])), "power-grip");
    assert_eq!(at(w, &zero(0x93, 0xc0, 5, &[0x10])), "kraids-lair");
    let after_kraid = [0x10, 4, 0x16, 0x1e];
    assert_eq!(at(w, &zero(0x93, 0xc0, 5, &after_kraid)), "speed-booster");
    let all_of_norfair = [0x10, 4, 0x16, 0x1e, 0x22];
    assert_eq!(at(w, &zero(0x97, 0xd3, 5, &all_of_norfair)), "imago");
    // Ridley first: Kraid still comes next
    let ridley_first = [0x10, 4, 0x16, 0x23, 0x25];
    assert_eq!(at(w, &zero(0x93, 0xc0, 5, &ridley_first)), "kraid");
    // the pirates take your suit, and the story goes on
    assert_eq!(at(w, &zero(0, 0, 0, &[0x1e, 0x25, 0x27, 0x41])), "sneak");
    assert_eq!(w.spot(&zero(0, 0, 0, &[0x4b])), Spot::Finished);
}

/// Golden Sun on the world map with these events, places and chests.
fn golden(events: &[u32], places: &[u32], chests: &[u32]) -> Snapshot {
    let bits = |on: &[u32], len: usize| {
        let mut b = vec![0u8; len];
        for e in on {
            b[(e / 8) as usize] |= 1 << (e % 8);
        }
        b
    };
    Snapshot(vec![
        (0x8400, vec![2, 0]),
        (0x8070, bits(places, 8)),
        (0x8140, bits(events, 0x40)),
        (0x8220, bits(chests, 8)),
    ])
}

#[test]
fn golden_sun_follows_the_towns() {
    let w = walkthrough_for("AGSE").expect("Golden Sun has a guide");
    let mut title = golden(&[], &[], &[]);
    title.0[0].1 = vec![0, 0];
    assert_eq!(w.spot(&title), Spot::NotPlaying);
    assert_eq!(at(w, &golden(&[], &[], &[])), "storm");
    assert_eq!(at(w, &golden(&[1], &[0], &[])), "sanctum");
    let past_goma = [0, 2, 8];
    assert_eq!(at(w, &golden(&[0x55], &past_goma, &[])), "kolima");
    // the lighthouse before the tree: the tree still comes next
    let lighthouse_first = [0x55, 0x2b, 0x73, 0x80];
    assert_eq!(
        at(w, &golden(&lighthouse_first, &[0, 2, 8, 0xb], &[])),
        "tret"
    );
    assert_eq!(at(w, &golden(&[0x44], &[0, 2, 8, 0xb], &[])), "imil");
    // Fuchin Temple's test can be skipped
    assert_eq!(at(w, &golden(&[0x44, 0x45, 0x9e], &[0], &[])), "xian");
    assert_eq!(at(w, &golden(&[0x1b7], &[0], &[])), "carry");
    assert_eq!(at(w, &golden(&[0x1b7], &[0], &[0x38])), "babi-lighthouse");
    assert_eq!(w.spot(&golden(&[0x1bb], &[0], &[])), Spot::Finished);
}

/// A Link to the Past's memory in a mode of the game, with single bytes set.
fn lttp(mode: u8, set: &[(u32, u8)]) -> Snapshot {
    let mut story = vec![0u8; 0x10];
    let mut save = vec![0u8; 0x400];
    for (a, v) in set {
        match a {
            0x3888..=0x3897 => story[(a - 0x3888) as usize] |= v,
            0xA000..=0xA3FF => save[(a - 0xA000) as usize] |= v,
            _ => panic!("{a:x} isn't in the save"),
        }
    }
    Snapshot(vec![(0x2C4A, vec![mode]), (0x3888, story), (0xA000, save)])
}

#[test]
fn link_to_the_past_lets_the_dark_world_go_in_any_order() {
    let w = walkthrough_for("AZLE").expect("A Link to the Past has a guide");
    // the prologue, seen on the real game: mode 0, then 7 once you're in bed
    assert_eq!(w.spot(&lttp(0, &[])), Spot::NotPlaying);
    assert_eq!(at(w, &lttp(7, &[])), "uncle");
    let uncle = [(0xA33D, 1), (0x388E, 1), (0x388F, 0x11)];
    assert_eq!(at(w, &lttp(7, &uncle)), "free-zelda");
    let mut led = uncle.to_vec();
    led.push((0x3893, 1));
    assert_eq!(at(w, &lttp(7, &led)), "sanctuary");
    assert_eq!(at(w, &lttp(9, &[(0xA33D, 1), (0x388E, 2)])), "elder-news");
    // the mountain before the desert's boss: the desert still comes next
    let glove = [(0xA33D, 1), (0xA330, 1), (0xA338, 1)];
    assert_eq!(at(w, &lttp(9, &glove)), "pendant-power");
    // Agahnim beaten, then the palaces
    assert_eq!(at(w, &lttp(9, &[(0xA041, 8)])), "hammer");
    let dark = [(0xA35A, 0x02), (0xA32D, 1)];
    assert_eq!(at(w, &lttp(9, &dark)), "flute");
    let thieves_first = [
        (0xA35A, 0x22),
        (0xA32E, 2),
        (0xA33A, 1),
        (0xA322, 1),
        (0xA338, 2),
    ];
    assert_eq!(at(w, &lttp(9, &thieves_first)), "swamp-palace");
    assert_eq!(at(w, &lttp(7, &[(0xA33F, 2)])), "agahnim-again");
    assert_eq!(at(w, &lttp(9, &[(0xA2DB, 0x20)])), "ganon");
    assert_eq!(w.spot(&lttp(26, &[(0xA2DB, 0x20)])), Spot::Finished);
}

/// Superstar Saga's memory with these event flags (the guide's `ev` numbers) and key items.
fn saga(events: &[u32], items: &[u32]) -> Snapshot {
    let bits = |on: &[u32], len: usize| {
        let mut b = vec![0u8; len];
        for e in on {
            b[(e / 8) as usize] |= 1 << (e % 8);
        }
        b
    };
    Snapshot(vec![
        (0x0DCA, vec![1]),
        (0xC2F8, bits(events, 0x120)),
        (0xC90A, bits(items, 8)),
    ])
}

#[test]
fn superstar_saga_lets_the_pieces_come_in_any_order() {
    let w = walkthrough_for("A88E").expect("Superstar Saga has a guide");
    let mut title = saga(&[], &[]);
    title.0[0].1 = vec![0];
    assert_eq!(w.spot(&title), Spot::NotPlaying);
    assert_eq!(at(w, &saga(&[], &[])), "cruiser");
    assert_eq!(at(w, &saga(&[0x234], &[])), "tolstar");
    assert_eq!(at(w, &saga(&[0x46], &[])), "goblets");
    assert_eq!(at(w, &saga(&[0x46, 0x31], &[])), "goblets");
    assert_eq!(at(w, &saga(&[0x827], &[])), "hand-powers");
    assert_eq!(at(w, &saga(&[0x827, 0x26A], &[])), "hand-powers");
    assert_eq!(at(w, &saga(&[0x237], &[])), "crabbie-grass");
    // the grass leaves the bag when Mario eats it, but by then the ship's card follows
    assert_eq!(at(w, &saga(&[0x237], &[0xC])), "membership");
    let learned = [0x3EB, 0x276, 0x277];
    assert_eq!(at(w, &saga(&learned, &[])), "piece-hermie");
    let theater_first = [0x3EB, 0x276, 0x277, 0x245, 0x873];
    assert_eq!(at(w, &saga(&theater_first, &[])), "piece-harhall");
    let all = [0x3EB, 0x276, 0x277, 0x245, 0x873, 0x1B4, 0xB8];
    assert_eq!(at(w, &saga(&all, &[])), "fake-beanstar");
    assert_eq!(at(w, &saga(&[0x22C], &[])), "fawful");
    assert_ne!(w.spot(&saga(&[0x87E], &[])), Spot::Finished);
    assert_eq!(w.spot(&saga(&[0xD0, 0x87E], &[])), Spot::Finished);
}

#[test]
fn aria_of_sorrow_asks_for_the_three_souls_before_graham() {
    let w = walkthrough_for("A2CE").expect("Aria of Sorrow has a guide");
    let m = |mode: u8, got: u8, boss: [u8; 2], souls: &[(usize, u8)]| {
        let mut held = vec![0u8; 0x60];
        for (at, v) in souls {
            held[at - 0x1B331] |= v;
        }
        Snapshot(vec![
            (0x8010, vec![mode]),
            (0x8360, vec![got, 0]),
            (0x837E, boss.to_vec()),
            (0x1B331, held),
        ])
    };
    let (undine, skula, bat) = ((0x1B36E, 0x10), (0x1B36E, 0x01), (0x1B354, 0x10));
    let (flame, succubus) = ((0x1B331, 0x10), (0x1B371, 0x01));
    assert_eq!(w.spot(&m(1, 0, [0, 0], &[])), Spot::NotPlaying);
    assert_eq!(at(w, &m(4, 0, [0, 0], &[])), "creaking-skull");
    assert_eq!(at(w, &m(4, 0x02, [0, 0x08], &[])), "flying-armor");
    assert_eq!(at(w, &m(4, 0x1E, [0, 0x98], &[])), "undine");
    assert_eq!(at(w, &m(4, 0x1E, [0, 0x98], &[undine])), "skula");
    assert_eq!(at(w, &m(4, 0x9E, [2, 0x98], &[undine, skula])), "giant-bat");
    assert_eq!(at(w, &m(4, 0x9E, [2, 0x98], &[bat])), "three-souls");
    assert_eq!(at(w, &m(4, 0x9E, [2, 0x98], &[bat, flame])), "three-souls");
    assert_eq!(
        at(w, &m(4, 0x9E, [2, 0x98], &[bat, flame, succubus])),
        "graham"
    );
    assert_eq!(at(w, &m(4, 0x9E, [3, 0x98], &[bat])), "julius");
    assert_eq!(w.spot(&m(6, 0x9E, [0x87, 0x98], &[bat])), Spot::Finished);
}

#[test]
fn circle_of_the_moon_moves_on_when_the_gallery_is_skipped() {
    let w = walkthrough_for("AAME").expect("Circle of the Moon has a guide");
    let m = |intro: u8, relics: u8, bosses: [u8; 2]| {
        let mut ev = vec![0u8; 0x13];
        ev[1] = intro;
        ev[0x10] = relics;
        ev[0x11] = bosses[0];
        ev[0x12] = bosses[1];
        Snapshot(vec![(0x2D379, ev)])
    };
    assert_eq!(w.spot(&m(0, 0, [0, 0])), Spot::NotPlaying);
    assert_eq!(at(w, &m(0x0A, 0, [0, 0])), "dash-boots");
    assert_eq!(at(w, &m(0x0A, 0x01, [0, 0])), "double");
    assert_eq!(at(w, &m(0x0A, 0x03, [0x08, 0])), "necromancer");
    assert_eq!(at(w, &m(0x0A, 0x03, [0x18, 0])), "tackle");
    assert_eq!(at(w, &m(0x0A, 0x0F, [0x38, 0])), "adramelech");
    assert_eq!(at(w, &m(0x0A, 0x0F, [0x78, 0])), "heavy-ring");
    assert_eq!(at(w, &m(0x0A, 0x1F, [0xF8, 0])), "cleansing");
    // Straight from Adramelech to the Waterway, leaving out the Gallery and the Warehouse.
    assert_eq!(at(w, &m(0x0A, 0x8F, [0x78, 0x02])), "last-key");
    assert_eq!(at(w, &m(0x0A, 0xDF, [0xF9, 0x07])), "dracula");
    assert_eq!(at(w, &m(0x0A, 0xDF, [0xF9, 0x0F])), "dracula-2");
    assert_eq!(w.spot(&m(0x0A, 0xDF, [0xF9, 0x1F])), Spot::Finished);
}

/// Harmony of Dissonance: (relics, the monster list by entry, what's worn, bag counts, the stone).
fn harmony(relics: u16, beaten: &[usize], gear: [u8; 4], bag: [u8; 2], stone: u8) -> Snapshot {
    let mut beast = vec![0u8; 0xD];
    for b in beaten {
        beast[b / 8] |= 1 << (b % 8);
    }
    Snapshot(vec![
        (0x8048, vec![1]),
        (0x207EA, bag.to_vec()),
        (0x20780, gear.to_vec()),
        (0x207BC, vec![stone]),
        (0x2083F, relics.to_le_bytes().to_vec()),
        (0x20854, beast),
    ])
}

#[test]
fn harmony_of_dissonance_counts_what_is_worn() {
    let w = walkthrough_for("ACHE").expect("Harmony of Dissonance has a guide");
    let bare = [0xFF, 0x2A, 0xFF, 0xFF];
    let worn = [0xFF, 0x2D, 0x2C, 0xFF];
    let late = [0x1E, 0x2E, 0x36, 0x37, 0x44];
    assert_eq!(at(w, &harmony(0, &[], bare, [0, 0], 0)), "lizard-tail");
    assert_eq!(at(w, &harmony(1, &[], bare, [0, 0], 0)), "sylph-feather");
    assert_eq!(at(w, &harmony(3, &[0x1E], bare, [0, 0], 0)), "devil");
    assert_eq!(
        at(w, &harmony(3, &late[..4], bare, [0, 0], 0)),
        "crushing-stone"
    );
    assert_eq!(at(w, &harmony(3, &late, bare, [0, 0], 1)), "bracelet");
    assert_eq!(at(w, &harmony(3, &late, bare, [1, 0], 1)), "pazuzu");
    // The bag count drops to 0 when it's put on.
    assert_eq!(
        at(w, &harmony(3, &late, [0xFF, 0x2A, 0x2C, 0xFF], [0, 0], 1)),
        "pazuzu"
    );
    // The ring found early doesn't move the story on.
    assert_eq!(at(w, &harmony(0x803, &[0x1E], bare, [0, 0], 0)), "devil");
    let all = [0x1E, 0x2E, 0x36, 0x37, 0x44, 0x49];
    assert_eq!(at(w, &harmony(7, &all, worn, [0, 0], 1)), "rib");
    assert_eq!(at(w, &harmony(0x907, &all, worn, [0, 0], 1)), "nail");
    assert_eq!(at(w, &harmony(0xFC7, &all, worn, [0, 0], 1)), "finale");
    let won = [0x1E, 0x2E, 0x36, 0x37, 0x44, 0x49, 0x61, 0x62, 0x63];
    assert_eq!(
        w.spot(&harmony(0xFC7, &won, worn, [0, 0], 1)),
        Spot::Finished
    );
}

/// A Game Boy guide's memory, as the console sees it, with these bytes set (or'd in).
fn gb_memory(w: &Walkthrough, set: &[(u32, u8)]) -> Snapshot {
    let mut regions: Vec<(u32, Vec<u8>)> = w
        .watches()
        .into_iter()
        .map(|(a, n)| (a, vec![0u8; n as usize]))
        .collect();
    for (addr, v) in set {
        let (base, bytes) = regions
            .iter_mut()
            .find(|(a, b)| (*a..*a + b.len() as u32).contains(addr))
            .unwrap_or_else(|| panic!("{addr:x} isn't watched"));
        bytes[(addr - *base) as usize] |= v;
    }
    Snapshot(regions)
}

#[test]
fn a_game_boy_color_cart_finds_its_guide_by_platform_as_well_as_code() {
    use slot_store::{rom_guide_key, Platform};
    let d = tempfile::tempdir().unwrap();
    // Link's Awakening DX and A Link to the Past share the code AZLE
    let mut gbc = vec![0u8; 0x8000];
    gbc[0x134..0x13f].copy_from_slice(b"ZELDA\0\0\0\0\0\0");
    gbc[0x13f..0x143].copy_from_slice(b"AZLE");
    gbc[0x143] = 0x80;
    let gbc_path = d.path().join("dx.gbc");
    std::fs::write(&gbc_path, &gbc).unwrap();
    let mut gba = vec![0u8; 0x200];
    gba[0xac..0xb0].copy_from_slice(b"AZLE");
    let gba_path = d.path().join("lttp.gba");
    std::fs::write(&gba_path, &gba).unwrap();
    let mut dmg = vec![0u8; 0x8000];
    dmg[0x134..0x13a].copy_from_slice(b"TETRIS");
    let dmg_path = d.path().join("tetris.gb");
    std::fs::write(&dmg_path, &dmg).unwrap();

    let dx = rom_guide_key(Platform::Gbc, &gbc_path).expect("a key for DX");
    assert_eq!(dx, "gbc:AZLE");
    assert_eq!(walkthrough_for(&dx).unwrap().name, "Link's Awakening DX");
    let lttp = rom_guide_key(Platform::Gba, &gba_path).expect("a key for the GBA game");
    assert_eq!(walkthrough_for(&lttp).unwrap().name, "A Link to the Past");
    // an old cart with no code in its header has no guide
    assert_eq!(rom_guide_key(Platform::Gb, &dmg_path), None);
    for code in ["gbc:AZ8E", "gbc:AZ7E"] {
        assert!(walkthrough_for(code).is_some(), "{code}");
    }
}

#[test]
fn links_awakening_follows_the_instruments_and_keys() {
    let w = walkthrough_for("gbc:AZLE").unwrap();
    let m = |set: &[(u32, u8)]| gb_memory(w, set);
    assert_eq!(w.spot(&m(&[])), Spot::NotPlaying);
    // seen on the real game: mode 0x0B once you're up in Marin's house
    assert_eq!(at(w, &m(&[(0xDB95, 0x0B)])), "shield");
    assert_eq!(at(w, &m(&[(0xDB95, 0x0B), (0xDB44, 1)])), "sword");
    // Roc's Feather in any of the twelve slots
    let feather = [(0xDB95, 0x0B), (0xDB07, 0x0A)];
    assert_eq!(at(w, &m(&feather)), "cello");
    // two instruments: Richard's leaves come next, then the key he's hiding
    let two = [(0xDB95, 0x0B), (0xDB65, 2), (0xDB66, 2)];
    assert_eq!(at(w, &m(&two)), "leaves");
    let handed = [(0xDB95, 0x0B), (0xDB65, 2), (0xDB66, 2), (0xDB15, 0xFF)];
    assert_eq!(at(w, &m(&handed)), "slime-key");
    let dug = [(0xDB95, 0x0B), (0xDB65, 2), (0xDB66, 2), (0xDB15, 6)];
    assert_eq!(at(w, &m(&dug)), "boots");
    assert_eq!(at(w, &m(&[(0xDB95, 0x0B), (0xDB6B, 2)])), "rod");
    assert_eq!(w.spot(&m(&[(0xDB95, 1)])), Spot::Finished);
}

#[test]
fn oracle_of_ages_follows_the_essences() {
    let w = walkthrough_for("gbc:AZ8E").unwrap();
    let m = |set: &[(u32, u8)]| gb_memory(w, set);
    assert_eq!(w.spot(&m(&[])), Spot::NotPlaying);
    // seen on the real game, just after the opening
    assert_eq!(at(w, &m(&[(0xC2EE, 2), (0xC69A, 0x04)])), "sword");
    assert_eq!(at(w, &m(&[(0xC2EE, 2), (0xC69A, 0x20)])), "maku-tree");
    assert_eq!(at(w, &m(&[(0xC2EE, 2), (0xC69D, 0x02)])), "graveyard-key");
    // three essences and the Switch Hook: the Skull Dungeon is still to finish
    let hook = [(0xC2EE, 2), (0xC6BF, 0x07), (0xC69B, 0x04)];
    assert_eq!(at(w, &m(&hook)), "skull");
    assert_eq!(at(w, &m(&[(0xC2EE, 2), (0xC6BF, 0x3F)])), "nayru");
    assert_eq!(w.spot(&m(&[(0xC2EE, 2), (0xC6D2, 0x10)])), Spot::Finished);
}

#[test]
fn oracle_of_seasons_follows_the_seasons_and_essences() {
    let w = walkthrough_for("gbc:AZ7E").unwrap();
    let m = |set: &[(u32, u8)]| gb_memory(w, set);
    assert_eq!(w.spot(&m(&[])), Spot::NotPlaying);
    assert_eq!(at(w, &m(&[(0xC2EE, 2)])), "sword");
    assert_eq!(at(w, &m(&[(0xC2EE, 2), (0xC692, 0x20)])), "gnarled-key");
    assert_eq!(at(w, &m(&[(0xC2EE, 2), (0xC6BB, 0x01)])), "rod");
    assert_eq!(at(w, &m(&[(0xC2EE, 2), (0xC692, 0x80)])), "winter");
    assert_eq!(at(w, &m(&[(0xC2EE, 2), (0xC6B0, 0x0A)])), "poison-moth");
    assert_eq!(at(w, &m(&[(0xC2EE, 2), (0xC6BB, 0x07)])), "flippers");
    assert_eq!(w.spot(&m(&[(0xC2EE, 2), (0xC6CF, 0x01)])), Spot::Finished);
}

/// GBA memory (RetroAchievements addresses) with a Pokémon save: `sb1`/`sb2` are where the game
/// put its save blocks (GBA addresses), kept at the pointers `p1`/`p2` (0 = no pointers, Ruby
/// and Sapphire). The player is named and `flags` are set.
fn pokemon(
    w: &Walkthrough,
    p: (u32, u32),
    sb: (u32, u32),
    flag_off: u32,
    flags: &[u32],
) -> Snapshot {
    let ra = |gba: u32| {
        if gba >= 0x0300_0000 {
            gba - 0x0300_0000
        } else {
            gba - 0x0200_0000 + 0x8000
        }
    };
    let mut mem = vec![0u8; 0x48000];
    if p.0 != 0 {
        mem[ra(p.0) as usize..][..4].copy_from_slice(&sb.0.to_le_bytes());
        mem[ra(p.1) as usize..][..4].copy_from_slice(&sb.1.to_le_bytes());
    }
    if sb.1 != 0 {
        mem[ra(sb.1) as usize] = 0xBB; // "A"
        for f in flags {
            mem[(ra(sb.0) + flag_off + f / 8) as usize] |= 1 << (f % 8);
        }
    }
    w.watch()
        .read(|a, n| mem.get(a as usize..(a + n) as usize).map(<[u8]>::to_vec))
}

#[test]
fn firered_and_leafgreen_follow_their_save_wherever_it_moves() {
    let w = walkthrough_for("BPGE").unwrap();
    assert!(std::ptr::eq(w, walkthrough_for("BPRE").unwrap()));
    let p = (0x0300_5008, 0x0300_500C);
    let at_ = |sb1: u32, flags: &[u32]| at(w, &pokemon(w, p, (sb1, 0x0202_45A0), 0x0EE0, flags));
    // the game moves its save block around; the guide follows
    for sb1 in [0x0202_5544, 0x0202_5554, 0x0202_55A4] {
        assert_eq!(at_(sb1, &[]), "starter");
        assert_eq!(at_(sb1, &[0x828, 0x829, 0x820]), "fossil");
    }
    // no save loaded yet: the pointers are 0
    assert_eq!(
        w.spot(&pokemon(w, (0x0300_5008, 0x0300_500C), (0, 0), 0, &[])),
        Spot::NotPlaying
    );
    // Blaine beaten: the Sevii Islands come next, but skipping them is fine
    let blaine = [
        0x828, 0x829, 0x820, 0x272, 0x821, 0x234, 0x237, 0x822, 0x894, 0x896, 0x823, 0x65C, 0x23D,
        0x897, 0x824, 0x239, 0x2A6, 0x65D, 0x825, 0x898, 0x1A8, 0x826,
    ];
    assert_eq!(at_(0x0202_5544, &blaine), "one-island");
    assert_eq!(
        at_(0x0202_5544, &[&blaine[..], &[0x827]].concat()),
        "victory-road"
    );
    assert_eq!(
        w.spot(&pokemon(w, p, (0x0202_5544, 0x0202_45A0), 0x0EE0, &[0x82C])),
        Spot::Finished
    );
}

#[test]
fn emerald_follows_its_save_wherever_it_moves() {
    let w = walkthrough_for("BPEE").unwrap();
    let p = (0x0300_5D8C, 0x0300_5D90);
    let at_ = |sb1: u32, flags: &[u32]| at(w, &pokemon(w, p, (sb1, 0x0202_4A9C), 0x1270, flags));
    for sb1 in [0x0202_5A3C, 0x0202_5A48] {
        assert_eq!(at_(sb1, &[]), "starter");
        assert_eq!(at_(sb1, &[0x860, 0x861, 0x876, 0x879]), "stone");
    }
    // Wattson beaten: Rock Smash is next, but it's loose
    assert_eq!(at_(0x0202_5A3C, &[0x869]), "rock-smash");
    assert_eq!(at_(0x0202_5A3C, &[0x869, 0x873]), "meteor-falls");
    assert_eq!(at_(0x0202_5A3C, &[0x86D]), "space-center");
    assert_eq!(
        w.spot(&pokemon(w, p, (0x0202_5A3C, 0x0202_4A9C), 0x1270, &[0x864])),
        Spot::Finished
    );
}

#[test]
fn ruby_and_sapphire_keep_their_save_in_one_place() {
    let w = walkthrough_for("AXPE").unwrap();
    assert!(std::ptr::eq(w, walkthrough_for("AXVE").unwrap()));
    let m = |flags: &[u32]| pokemon(w, (0, 0), (0x0202_5734, 0x0202_4EA4), 0x1220, flags);
    assert_eq!(at(w, &m(&[])), "starter");
    assert_eq!(at(w, &m(&[0x800, 0x801, 0x816, 0x819, 0x807])), "devon");
    assert_eq!(at(w, &m(&[0x6F])), "hideout");
    assert_eq!(at(w, &m(&[0x81])), "cave-of-origin");
    assert_eq!(w.spot(&m(&[0x804])), Spot::Finished);
}

/// Mother 1+2: `game` says which one runs, and each has its flags.
fn mothers(game: u8, m1: &[u32], m2: &[u32]) -> Snapshot {
    let mut one = vec![0u8; 0x20];
    m1.iter().for_each(|f| one[*f as usize / 8] |= 1 << (f % 8));
    let mut two = vec![0u8; 0x80];
    m2.iter().for_each(|f| two[*f as usize / 8] |= 1 << (f % 8));
    Snapshot(vec![
        (0x7C, vec![9]),
        (0xB8, vec![1]),
        (0x384, vec![game]),
        (0x1B10, vec![1]),
        (0x1FC8, two),
        (0x3390, one),
    ])
}

#[test]
fn both_mothers_have_a_guide_and_only_the_running_one_speaks() {
    let first = walkthrough_for("A2UJ").unwrap();
    let both = first.on_this_cart();
    assert_eq!(
        both.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(),
        ["Mother", "Mother 2"]
    );
    let (m1, m2) = (both[0], both[1]);
    let one = mothers(2, &[0xF0], &[0x68, 0x40]);
    assert_eq!(at(m1, &one), "m1-basement");
    assert_eq!(m2.spot(&one), Spot::NotPlaying);
    let two = mothers(1, &[0xF0], &[0x68, 0x40]);
    assert_eq!(at(m2, &two), "m2-giant-step");
    assert_eq!(m1.spot(&two), Spot::NotPlaying);
    let menu = mothers(0, &[0xF0], &[0x68]);
    assert!(both.iter().all(|w| w.spot(&menu) == Spot::NotPlaying));
}

/// A Sanctuary skipped on the way isn't forgotten before the last one.
#[test]
fn mother_2_sends_you_back_for_a_missing_melody() {
    let m2 = walkthrough_for("A2UJ").unwrap().on_this_cart()[1];
    let most = [0xB6, 0xB7, 0xB8, 0xB9, 0xBB, 0xBC];
    assert_eq!(at(m2, &mothers(1, &[], &most)), "m2-melodies");
    let with_fire = [&most[..], &[0xBD]].concat();
    assert_eq!(at(m2, &mothers(1, &[], &with_fire)), "m2-melodies");
    let seven = [&most[..], &[0xBA]].concat();
    assert_eq!(at(m2, &mothers(1, &[], &seven)), "m2-fire-spring");
}

/// Mother 3 keeps one story counter per chapter, and chapter 5 winds chapter 4's back to 66.
#[test]
fn mother_3_follows_the_chapter_counters() {
    let w = walkthrough_for("A3UJ").unwrap();
    let m = |set: &[(usize, u8)]| {
        let mut p = vec![0u8; 0x20];
        set.iter().for_each(|(n, v)| p[*n] = *v);
        Snapshot(vec![(0xCBE0, p)])
    };
    let past = |upto: usize, more: &[(usize, u8)]| {
        let order = [0x14, 1, 2, 3, 4, 0x15, 0x16, 0x17];
        let mut set: Vec<_> = order[..upto].iter().map(|n| (*n, 255)).collect();
        set.extend(more);
        m(&set)
    };
    assert_eq!(w.spot(&m(&[(1, 1)])), Spot::NotPlaying);
    assert_eq!(at(w, &m(&[(1, 1), (0x14, 2)])), "prologue");
    assert_eq!(at(w, &past(1, &[(1, 2)])), "fuel");
    assert_eq!(at(w, &past(2, &[(2, 2)])), "castle");
    assert_eq!(at(w, &past(4, &[(4, 46)])), "duster");
    assert_eq!(at(w, &past(5, &[(0x15, 2)])), "unknown-valley");
    assert_eq!(at(w, &past(5, &[(4, 66), (0x15, 16)])), "junk-heap");
    // chapter 7: the trips have counters of their own
    let trips = |t: &[(usize, u8)]| past(7, &[&[(4, 66), (0x17, 26)][..], t].concat());
    assert_eq!(at(w, &trips(&[])), "lab");
    assert_eq!(at(w, &trips(&[(0xF, 34)])), "mole-hole");
    assert_eq!(
        at(w, &trips(&[(0xF, 34), (0x10, 16), (0x11, 2)])),
        "volcano"
    );
    let back = [(0xF, 34), (0x10, 16), (0x11, 26), (0x12, 12), (0x17, 34)];
    assert_eq!(at(w, &trips(&back)), "pickles");
    assert_eq!(at(w, &past(8, &[(4, 66), (0x18, 2)])), "limo");
    assert_eq!(w.spot(&past(8, &[(0x18, 60)])), Spot::Finished);
}

#[test]
fn shantae_advance_follows_its_story_flags() {
    let w = walkthrough_for("#1193dad9").unwrap();
    let m = |flags: &[usize], own: &[usize], done: u8| {
        let mut f = vec![0u8; 0x20];
        flags.iter().for_each(|n| f[n / 8] |= 1 << (n % 8));
        let mut o = vec![0u8; 0x20];
        own.iter().for_each(|n| o[*n] = 1);
        Snapshot(vec![
            (0x0008, f),
            (0x0EE0, o),
            (0x0F6C, vec![done]),
            (0x3055, vec![5]),
        ])
    };
    assert_eq!(at(w, &m(&[], &[], 0)), "risky-attack");
    assert_eq!(at(w, &m(&[1, 2], &[], 0)), "toolbox");
    assert_eq!(at(w, &m(&[0x12], &[], 0)), "monkey");
    // the crypt before the maze's boss: still sent to the boss
    assert_eq!(at(w, &m(&[0x12], &[0xC, 0xD], 0)), "boris");
    assert_eq!(at(w, &m(&[0x12, 0x18], &[0xC], 0)), "crab");
    assert_eq!(at(w, &m(&[0x1C], &[0xC, 0xD], 0)), "naga-map");
    // the ice can be broken before the maze is done
    assert_eq!(at(w, &m(&[0x2F, 0x2E, 0x32], &[0xE, 0xF], 0)), "pepperpex");
    assert_eq!(at(w, &m(&[0x52], &[0x11], 0)), "fix-bog");
    assert_eq!(at(w, &m(&[0x5F, 0x60], &[], 0)), "risky");
    assert_eq!(w.spot(&m(&[0x5F, 0x60], &[], 80)), Spot::Finished);
}

#[test]
fn a_cart_with_a_blank_code_goes_by_its_first_bytes() {
    use slot_store::{header_index, rom_guide_key, Platform};
    let d = tempfile::tempdir().unwrap();
    let rom = |name: &str, fill: u8| {
        let path = d.path().join(name);
        let mut bytes = vec![fill; 0x2000];
        bytes[0xa0..0xb0].fill(0);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let (one, two) = (rom("one.gba", 1), rom("two.gba", 2));
    let key = rom_guide_key(Platform::Gba, &one).unwrap();
    assert!(key.starts_with('#') && key.len() == 9, "{key}");
    assert_ne!(Some(&key), rom_guide_key(Platform::Gba, &two).as_ref());
    // the shelf's seal goes by the same key
    assert_eq!(header_index::gba_code(&one), key);
}

/// Sword of Mana tells two stories. A new game has the marks of the other one's opening on.
#[test]
fn sword_of_mana_has_a_guide_for_each_story() {
    let w = walkthrough_for("AVSE").unwrap();
    let guides = w.on_this_cart();
    assert_eq!(guides.len(), 2);
    let (hero, girl) = (guides[0], guides[1]);
    let m = |flags: &[u32], n11: u8| {
        let mut f = vec![0u8; 130];
        for n in flags {
            f[*n as usize / 8] |= 1 << (n % 8);
        }
        let mut n = vec![0u8; 16];
        n[5] = n11 << 4;
        let still = vec![0u8; 4];
        Snapshot(vec![
            (0x83B4, still.clone()),
            (0x1C8D0, f),
            (0x1C952, n),
            (0x282D4, still),
        ])
    };
    let him = [2, 19, 26, 32, 33, 34, 75, 521, 530, 554, 716, 900];
    let her = [
        1, 4, 7, 52, 68, 69, 83, 84, 97, 99, 510, 519, 530, 565, 703, 717, 750,
    ];
    let with = |base: &[u32], more: &[u32]| [base, more].concat();
    for g in [hero, girl] {
        assert_eq!(g.spot(&m(&[], 0)), Spot::NotPlaying, "title screen");
    }
    assert_eq!(at(hero, &m(&him, 0)), "hero-arena");
    assert_eq!(girl.spot(&m(&him, 0)), Spot::NotPlaying);
    assert_eq!(at(girl, &m(&her, 0)), "girl-cottage");
    assert_eq!(hero.spot(&m(&her, 0)), Spot::NotPlaying);
    assert_eq!(at(hero, &m(&with(&him, &[27, 51]), 0)), "hero-undine");
    assert_eq!(at(hero, &m(&with(&him, &[638]), 1)), "hero-menos");
    assert_eq!(at(hero, &m(&with(&him, &[638]), 2)), "hero-manor");
    assert_eq!(at(girl, &m(&with(&her, &[801]), 0)), "girl-menos");
    assert_eq!(at(girl, &m(&with(&her, &[801]), 1)), "girl-manor");
    assert_eq!(at(girl, &m(&with(&her, &[679]), 1)), "girl-sanctuary");
}

/// Scurge: Hive keeps a byte for every scene that has played.
#[test]
fn scurge_hive_goes_by_the_scenes_that_have_played() {
    let w = walkthrough_for("BHVE").unwrap();
    let m = |scenes: &[usize], own: &[usize], weapons: &[usize]| {
        let mut held = vec![0u8; 0x11];
        held[0xA] = 1; // the plain shot
        own.iter().for_each(|n| held[*n] = 1);
        weapons.iter().for_each(|n| held[0xA + n] = 1);
        let mut s = vec![0u8; 0x300];
        scenes.iter().for_each(|n| s[*n] = 1);
        Snapshot(vec![(0x20949, held), (0x20B0A, s)])
    };
    assert_eq!(w.spot(&m(&[], &[], &[])), Spot::NotPlaying, "title screen");
    assert_eq!(at(w, &m(&[24, 30], &[], &[])), "ship");
    assert_eq!(at(w, &m(&[24, 30, 169], &[], &[])), "land");
    assert_eq!(at(w, &m(&[30, 169, 475], &[0], &[3])), "cyclops");
    assert_eq!(at(w, &m(&[30, 189, 623], &[0], &[3, 6])), "cryo");
    assert_eq!(at(w, &m(&[30, 595], &[0, 4], &[3, 4, 6])), "deadscape");
    assert_eq!(at(w, &m(&[30, 669, 670], &[0, 4], &[1, 5])), "boost");
    assert_eq!(at(w, &m(&[30, 715], &[3], &[2])), "source");
    assert_eq!(w.spot(&m(&[30, 734], &[3], &[2])), Spot::Finished);
}

/// Chain of Memories: you choose which world each floor becomes, and the guide goes with you.
#[test]
fn chain_of_memories_follows_the_worlds_you_pick() {
    let sora = walkthrough_for("B8CP").unwrap();
    let both = sora.on_this_cart();
    assert_eq!(both.len(), 2);
    let riku = both[1];
    // the world you stand in, the worlds of the floors so far, and the world cards in hand
    let m = |now: u8, floors: &[u8], cards: u16| {
        let mut list = vec![0u8; 0x34];
        (0..)
            .zip(floors)
            .for_each(|(i, w): (usize, &u8)| list[4 * i] = *w);
        let mut save = cards.to_le_bytes().to_vec();
        save.extend([0; 4]);
        save.extend(list);
        Snapshot(vec![
            (0x3CA98, vec![0]),
            (0x421CC, vec![now]),
            (0x422F4, vec![0; 0x20]),
            (0x42340, save),
            (0x44B85, vec![0]),
        ])
    };
    let blank = m(0, &[], 0);
    assert_eq!(sora.spot(&blank), Spot::NotPlaying);
    assert_eq!(riku.spot(&blank), Spot::NotPlaying);
    // every card is "in hand" while the opening plays
    assert_eq!(at(sora, &m(0, &[10], 0xFFFF)), "town");
    assert_eq!(riku.spot(&m(0, &[10], 0xFFFF)), Spot::NotPlaying);
    assert_eq!(at(sora, &m(10, &[10], 0)), "town");
    // Axel beaten, five cards in hand, then Monstro first and Halloween Town second
    assert_eq!(at(sora, &m(0, &[10], 0x3D)), "agrabah");
    assert_eq!(at(sora, &m(5, &[10, 5], 0x2D)), "monstro");
    assert_eq!(at(sora, &m(6, &[10, 5, 6], 0x0D)), "halloween");
    // back down in a world that's done: the next one still to do
    assert_eq!(at(sora, &m(5, &[10, 5, 6], 0x0D)), "agrabah");
    assert_eq!(at(sora, &m(3, &[10, 5, 6, 1, 4, 3], 0)), "olympus");
    let (few, more) = (m(6, &[10, 5, 6], 0x0D), m(3, &[10, 5, 6, 1, 4, 3], 0));
    assert!(sora.share(&few) < sora.share(&more));
    assert_eq!(at(sora, &m(0, &[10, 5, 6, 1, 4, 3], 0x4C2)), "atlantica");
    assert_eq!(at(sora, &m(13, &[10, 5, 6, 1, 4, 3, 13], 0xC2)), "hundred");
    let done = [10, 5, 6, 1, 4, 3, 13, 8, 7, 2, 11, 9, 12];
    assert_eq!(at(sora, &m(0, &done[..10], 0x800)), "twilight");
    assert_eq!(at(sora, &m(11, &done[..11], 0)), "twilight");
    assert_eq!(at(sora, &m(9, &done[..12], 0)), "islands");
    assert_eq!(at(sora, &m(12, &done, 0)), "axel2");
    let mut end = m(12, &done, 0);
    end.0[2].1[2] = 1; // Castle Oblivion's page in the journal
    assert_eq!(at(sora, &end), "final");
    end.0[0].1[0] = 71;
    assert_eq!(sora.spot(&end), Spot::Finished);
    // Riku's floors
    assert_eq!(at(riku, &m(8, &[8], 0)), "r-dragon");
    assert_eq!(sora.spot(&m(8, &[8], 0)), Spot::NotPlaying);
    assert_eq!(at(riku, &m(0, &[8], 0x251)), "r-agrabah");
    assert_eq!(at(riku, &m(10, &[8, 10], 0x51)), "r-town");
    assert_eq!(at(riku, &m(0, &[8, 10, 1, 5, 7], 0x2E)), "r-atlantica");
    assert_eq!(at(riku, &m(4, &[8, 10, 1, 5, 7, 4], 0x26)), "r-wonderland");
    let last = [8, 10, 1, 5, 7, 4, 3, 2, 6, 9, 11, 12];
    assert_eq!(at(riku, &m(12, &last, 0)), "r-ansem");
}

/// Guides on one cartridge are watched together and told apart by step id.
#[test]
fn guides_on_one_cartridge_get_along() {
    for w in walkthroughs() {
        let all = w.on_this_cart();
        if all.len() == 1 {
            assert_eq!(Walkthrough::watch_all(&all), w.watch());
            continue;
        }
        let watch = Walkthrough::watch_all(&all);
        let mut ids: Vec<&str> = Vec::new();
        for g in all {
            assert!(g.watch().pointers.is_empty(), "{}: pointers", g.name);
            for (from, len) in g.watches() {
                let within = |r: &(u32, u32)| r.0 <= from && from + len <= r.0 + r.1;
                assert!(watch.runs.iter().any(within), "{}: {from:x}", g.name);
            }
            ids.extend(g.steps.iter().map(|s| s.id.as_str()));
        }
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "{}: a step id twice", w.name);
    }
}

use slot::ach_page::{stats_line, AchPage};
use slot_ra::{Achievement, Kind};

/// The sample page; with SCRATCH_PNG_DIR and BADGES (a folder of badge PNGs named by badge id,
/// 13409-13415) set it also writes ach-a/b/c.png to look at.
#[test]
fn the_page_lists_earned_first_and_hides_story_spoilers() {
    let out = std::env::var("SCRATCH_PNG_DIR").ok();
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("Saves/RetroAchievements/badges");
    std::fs::create_dir_all(&dir).unwrap();
    if let Ok(src) = std::env::var("BADGES") {
        for e in std::fs::read_dir(&src).unwrap() {
            let p = e.unwrap().path();
            std::fs::copy(&p, dir.join(p.file_name().unwrap())).unwrap();
        }
    }
    let a = |id: u32, t: &str, d: &str, pts, kind, un, rar, badge: u32, meas| Achievement {
        id,
        title: t.into(),
        description: d.into(),
        points: pts,
        kind,
        unlocked: un,
        unlock_time: if un { id as i64 } else { 0 },
        badge: badge.to_string(),
        measured_percent: meas,
        rarity: rar,
    };
    let rows = vec![
        a(1, "First Steps", "Leave the village and reach the first town", 2, Kind::Progression, true, 81.2, 13409, 0.0),
        a(2, "Pocket Money", "Have 10,000 coins at once", 5, Kind::Standard, true, 34.0, 13410, 0.0),
        a(3, "Into the Mountains", "Defeat the guardian of the northern pass", 10, Kind::Progression, false, 52.5, 13411, 0.0),
        a(4, "Collector", "Find all 50 hidden figurines scattered across the world, including the ones in the optional dungeons", 25, Kind::Standard, false, 4.3, 13412, 38.0),
        a(5, "Don't Blink", "Win the race at the festival before it ends forever", 10, Kind::Missable, false, 12.8, 13413, 0.0),
        a(6, "The End?", "See the credits", 25, Kind::Win, false, 10.9, 13414, 0.0),
        a(7, "Fisher", "Catch every kind of fish", 10, Kind::Standard, false, 2.1, 13415, 0.0),
    ];
    let t = slot_store::RaTimes {
        game: 1,
        players: 16964,
        beat: Some(18.27),
        beat_n: 1851,
        complete: Some(27.63),
        complete_n: 150,
        ..Default::default()
    };
    assert_eq!(
        stats_line(&t).as_deref(),
        Some("Beaten by 10.9% in 18h 16m · 100% by 0.9% in 27h 37m")
    );
    let mut page = AchPage::new(
        "Golden Sun".into(),
        rows,
        Some(root.path()),
        vec!["You've played 5h 01m · about 15 hours of story left".into()]
            .into_iter()
            .chain(stats_line(&t))
            .collect(),
        Some(slot_ui::AchTrail {
            main: 21.0,
            plus: Some(26.0),
            all: Some(33.0),
            played: 5.0,
            along: 21.0 * 2.0 / 7.0,
        }),
    );
    let order: Vec<u32> = page.rows.iter().map(|a| a.id).collect();
    assert_eq!(
        order,
        [2, 1, 3, 5, 6, 4, 7],
        "earned (newest first), then most earned first"
    );
    assert_eq!(page.summary(), (2, 7, 7, 87));
    let story = page.rows[2].clone();
    assert!(
        page.hidden(&story),
        "a locked story milestone starts hidden"
    );
    assert!(
        !page.hidden(&page.rows[1].clone()),
        "an earned one never is"
    );
    page.step(2, 5);
    assert!(page.peek());
    assert!(!page.hidden(&story), "Y shows it");
    assert!(page.peek());
    assert!(page.hidden(&story), "and Y again hides it");
    page.step(1, 5);
    assert!(!page.peek(), "only story milestones can be peeked at");
    assert!(!page.step(-10, 5) || page.selected == 0);
    assert!(!page.step(-1, 5), "the top is the top");
    let t0 = std::time::Instant::now();
    for _ in 0..10 {
        let _ = page.draw(720, 422);
    }
    eprintln!("ach page draw: {:?} each", t0.elapsed() / 10);
    let Some(out) = out else { return };
    for (name, steps) in [("ach-a", 0), ("ach-b", 2), ("ach-c", 5)] {
        for _ in 0..steps {
            page.step(1, slot_ui::ach_rows_in_view(422, true));
        }
        let f = page.draw(720, 422);
        let file = std::fs::File::create(format!("{out}/{name}.png")).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), f.w, f.h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&f.rgba).unwrap();
    }
}

fn listed(
    id: u32,
    kind: Kind,
    got: bool,
    rarity: f32,
    points: u32,
    measured: f32,
) -> slot_ra::Listed {
    slot_ra::Listed {
        id,
        title: format!("A{id}"),
        points,
        rarity,
        measured,
        kind,
        got,
        when: 0,
    }
}

#[test]
fn rarity_stands_in_for_typical_times_and_counts_feed_the_100_percent() {
    let p = slot_ra::GameProgress {
        game: 1,
        total: 6,
        story_total: 4,
        story_reached: 2,
        list: vec![
            listed(1, Kind::Standard, true, 80.0, 5, 0.0),
            listed(2, Kind::Progression, true, 60.0, 5, 0.0),
            listed(3, Kind::Progression, true, 20.0, 5, 0.0),
            listed(4, Kind::Progression, false, 15.0, 5, 0.0),
            listed(5, Kind::Win, false, 10.0, 10, 0.0),
            listed(6, Kind::Standard, false, 5.0, 10, 50.0),
        ],
        ..Default::default()
    };
    let mut record = slot_store::PlayRecord::default();
    record.milestones.insert(3, 7200);
    let s = slot::achievements::story_of(&p, None, &record).unwrap();
    assert_eq!((s.reached, s.total), (2, 4));
    // ln(80/20) / ln(80/10) = 2/3 of the way, next at ln(80/15) / ln(80/10)
    assert!((s.last_share.unwrap() - 2.0 / 3.0).abs() < 0.01);
    assert!((s.next_share.unwrap() - (80f32 / 15.0).ln() / 8f32.ln()).abs() < 0.01);
    assert_eq!(
        s.last_played,
        Some(2.0),
        "the play time noted when it unlocked"
    );
    // the rest: 5 of 15 points earned, and half of a 10-point counting one
    assert!((s.extras_done.unwrap() - 10.0 / 15.0).abs() < 0.01);

    // RetroAchievements' typical unlock times win over rarity
    let mut t = slot_store::RaTimes {
        beat: Some(20.0),
        ..Default::default()
    };
    t.ach.insert(3, 5.0);
    let s = slot::achievements::story_of(&p, Some(&t), &record).unwrap();
    assert_eq!(s.last_share, Some(0.25));
}

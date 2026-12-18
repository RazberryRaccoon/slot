macro_rules! eprintln {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

mod atomic;
mod bindings;
pub mod cart_shell;
mod collections;
mod config;
mod core;
mod game_info;
pub mod gb;
mod gb_palette;
mod gba;
mod guides;
pub mod header_index;
mod hltb;
pub mod ini;
#[cfg(feature = "nds")]
mod nds_header;
pub mod overlay;
mod platform;
mod play_log;
mod ring;
mod scan;
mod shots;
mod slot_state;
mod sound;
mod stamp;
mod walkthrough;
mod zone;

pub use atomic::{atomic_write, sweep_temps, write_at_once, SLOW_CARD_MS, WRITE_AT_ONCE};
pub use bindings::{
    read_carousel, read_controls, read_shortcuts, write_carousel, write_controls, write_shortcuts,
    Binding, CarouselAction, CarouselKeys, Controls, Device, GameButton, Modifier, Shortcut,
    ShortcutKeys, COLLECTION_ACTIONS, SHELF_ACTIONS,
};
pub use cart_shell::{Outline, ShellChoice, ShellFinish, CART_SHELL_FILE, LABELS_SHELL_FILE};
pub use collections::{
    delete_collection, name_ok, read_collections, write_collection, write_order, Collection,
    COLLECTIONS_DIR, ORDER_FILE,
};
pub use config::{move_config, CONFIG_DIR};
pub use core::{
    core_for_platform, read_selected_cores, write_selected_core, Core, SELECTED_CORE_FILE,
};
pub use game_info::{game_info_path, read_game_info, GameInfo, GameInfoTable, GAME_INFO_FILE};
pub use gb_palette::{GbColors, GbPalette};
pub use gba::{header_clean, header_code, header_title, header_title_code};
pub use guides::{
    decode_guide, find_guide, read_guide, read_guide_spot, write_guide_spot, GuideSpot, GUIDES_DIR,
    GUIDE_SPOTS_FILE,
};
pub use hltb::{
    estimate, hltb_path, length_mood, milestones_text, progress_phrase, ra_times_path, read_hltb,
    short_hours, time_left_short, time_left_text, Estimate, Hltb, HltbTable, RaTimes, Story,
    HLTB_FILE,
};
#[cfg(feature = "nds")]
pub use nds_header::{read_banner, NdsBanner};
pub use overlay::{overlay_entries, OverlayEntry, OverlayPart};
pub use platform::Platform;
pub use play_log::{
    month_key, play_log_path, play_time_text, read_play_log, write_play_log, PlayLog, PlayRecord,
    PLAY_LOG_FILE,
};
pub use ring::{is_stamp, StateEntry, StateRing, RING_MAX};
pub use scan::{
    clean_label, initial, is_hidden, label_tags, listing, scan, scan_platform, sort_key, Cart,
    StoreError,
};
pub use shots::{shot_stamp, ShotDir, ShotEntry, SCREENSHOTS_DIR};
pub use slot_state::{
    bezel_for_scale, bezel_scale, legacy_turbo_off, read_slot_state, write_slot_state, Appearance,
    BatteryDisplay, BezelPick, Blending, KidMode, Recent, Scale, Shader, ShelfMode, SlotState,
    StartShelf, Stretch, WallpaperPick, WallpaperTint, BLUE_LIGHT_MAX, BRIGHTNESS_MAX,
    CONTRAST_MAX, DIM_MAX, FF_SPEEDS, FF_SPEED_DEFAULT, KID_SHELF_ALL, LID_OFF_MIN, RECENTS_MAX,
    SATURATION_MAX, SUNLIGHT_MAX, VOLUME_MAX,
};
pub use sound::{song_path, songs, Loudness, MusicPick, SoundPack, MUSIC_DIR};
pub use stamp::{
    civil_from_days, days_from_civil, days_in_month, format_stamp, parse_stamp, stamp_now,
};
pub use walkthrough::{
    guide_key, has_walkthrough, read_guide_step, report_hint, rom_guide_key, walkthrough_for,
    walkthroughs, write_guide_step, Snapshot, Spot, Step, StepSince, Walkthrough, Watch,
    GUIDE_REPORTS_FILE, GUIDE_STEPS_FILE,
};
pub use zone::Zone;

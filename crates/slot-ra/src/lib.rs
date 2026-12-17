//! RetroAchievements for slot (casual mode only), through rcheevos' rc_client (MIT, vendored).
//! Offline first: everything a game needs is cached on the card, unlocks are written down the
//! moment they happen and reach the server whenever Wi-Fi is up.
mod client;
mod ffi;
mod progress;
mod store;

pub use client::{
    Achievement, CoreMemory, Event, Kind, MemoryDescriptor, MemoryView, Ra, Summary, Transport,
};
pub use progress::{game_progress, GameProgress, Listed};
pub use store::{LocalUnlock, Store, DIR};

/// RetroAchievements' console ids for slot's systems.
pub const GAME_BOY: u32 = 4;
pub const GAME_BOY_COLOR: u32 = 6;
pub const GAME_BOY_ADVANCE: u32 = 5;

/// A ROM's RetroAchievements hash (md5 of the whole file for GB, GBC and GBA).
pub fn rom_hash(rom: &[u8]) -> String {
    let mut out = [0 as std::ffi::c_char; 33];
    unsafe { ffi::slot_ra_md5(rom.as_ptr(), rom.len(), out.as_mut_ptr()) };
    out[..32].iter().map(|c| *c as u8 as char).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_hash_is_the_files_md5() {
        assert_eq!(super::rom_hash(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(super::rom_hash(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    }
}

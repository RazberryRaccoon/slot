//! The Sound settings: which button sounds to play, and what plays at the shelf. Songs are the
//! .mp3 and .wav files the player drops in the card's `Music` folder.

use std::path::{Path, PathBuf};

pub const MUSIC_DIR: &str = "Music";

/// The voice the button sounds are played in.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Hash)]
pub enum SoundPack {
    Off,
    #[default]
    Classic,
    Wood,
    Felt,
    Kalimba,
    Bubble,
    Chip,
}

impl SoundPack {
    pub const ALL: [SoundPack; 7] = [
        SoundPack::Off,
        SoundPack::Classic,
        SoundPack::Wood,
        SoundPack::Felt,
        SoundPack::Kalimba,
        SoundPack::Bubble,
        SoundPack::Chip,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SoundPack::Off => "off",
            SoundPack::Classic => "classic",
            SoundPack::Wood => "wood",
            SoundPack::Felt => "felt",
            SoundPack::Kalimba => "kalimba",
            SoundPack::Bubble => "bubble",
            SoundPack::Chip => "chip",
        }
    }

    pub fn parse(value: &str) -> Option<SoundPack> {
        SoundPack::ALL.into_iter().find(|p| p.key() == value)
    }

    pub fn step(self, right: bool) -> SoundPack {
        step(&SoundPack::ALL, self, right)
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Loudness {
    Low,
    #[default]
    Medium,
    High,
}

impl Loudness {
    pub const ALL: [Loudness; 3] = [Loudness::Low, Loudness::Medium, Loudness::High];

    pub fn key(self) -> &'static str {
        match self {
            Loudness::Low => "low",
            Loudness::Medium => "medium",
            Loudness::High => "high",
        }
    }

    pub fn parse(value: &str) -> Option<Loudness> {
        Loudness::ALL.into_iter().find(|l| l.key() == value)
    }

    pub fn step(self, right: bool) -> Loudness {
        step(&Loudness::ALL, self, right)
    }

    pub fn gain(self) -> f32 {
        match self {
            Loudness::Low => 0.4,
            Loudness::Medium => 0.7,
            Loudness::High => 1.0,
        }
    }
}

fn step<T: Copy + PartialEq>(all: &[T], now: T, right: bool) -> T {
    let at = all.iter().position(|t| *t == now).unwrap_or(0);
    let by = if right { 1 } else { all.len() - 1 };
    all[(at + by) % all.len()]
}

/// What plays at the shelf.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum MusicPick {
    Off,
    /// Every song in the folder, in a new order each time round.
    #[default]
    Shuffle,
    /// One song, over and over: its file name.
    Song(String),
}

impl MusicPick {
    // a song's file name always has a dot in it, so it can't be mistaken for the other two
    pub fn key(&self) -> &str {
        match self {
            MusicPick::Off => "off",
            MusicPick::Shuffle => "shuffle",
            MusicPick::Song(name) => name,
        }
    }

    pub fn parse(value: &str) -> MusicPick {
        match value {
            "off" => MusicPick::Off,
            "" | "shuffle" => MusicPick::Shuffle,
            name => MusicPick::Song(name.to_string()),
        }
    }

    /// The next choice: Off, Shuffle, then each song.
    pub fn step(&self, songs: &[String], right: bool) -> MusicPick {
        let mut all = vec![MusicPick::Off, MusicPick::Shuffle];
        all.extend(songs.iter().cloned().map(MusicPick::Song));
        let n = all.len();
        // a song that has left the card counts as Shuffle, which is what it plays as
        let at = all.iter().position(|p| p == self).unwrap_or(1);
        all.swap_remove((at + if right { 1 } else { n - 1 }) % n)
    }
}

/// The songs in the card's Music folder, by name. Mac leftovers (`._song.mp3`) are not songs.
pub fn songs(root: &Path) -> Vec<String> {
    let Ok(dir) = std::fs::read_dir(root.join(MUSIC_DIR)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = dir
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .filter(|name| {
            Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("mp3") || e.eq_ignore_ascii_case("wav"))
        })
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

pub fn song_path(root: &Path, name: &str) -> PathBuf {
    root.join(MUSIC_DIR).join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_songs_are_listed_and_in_order() {
        let d = tempfile::tempdir().unwrap();
        assert!(songs(d.path()).is_empty(), "no folder, no songs");
        let dir = d.path().join(MUSIC_DIR);
        std::fs::create_dir_all(dir.join("folder.mp3.d")).unwrap();
        for name in ["b.MP3", "A.wav", "._b.MP3", "notes.txt", ".DS_Store"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        assert_eq!(songs(d.path()), ["A.wav", "b.MP3"]);
    }

    #[test]
    fn the_music_choice_goes_round_and_survives_being_written_down() {
        let songs = ["a.mp3".to_string(), "b.wav".to_string()];
        let mut at = MusicPick::Off;
        for want in ["shuffle", "a.mp3", "b.wav", "off"] {
            at = at.step(&songs, true);
            assert_eq!(at.key(), want);
            assert_eq!(MusicPick::parse(at.key()), at);
        }
        assert_eq!(at.step(&songs, false).key(), "b.wav");
        let gone = MusicPick::Song("gone.mp3".into());
        assert_eq!(gone.step(&songs, true).key(), "a.mp3");
        assert_eq!(MusicPick::Off.step(&[], true), MusicPick::Shuffle);
    }

    #[test]
    fn packs_and_loudness_come_back_from_their_keys() {
        for p in SoundPack::ALL {
            assert_eq!(SoundPack::parse(p.key()), Some(p));
            assert_eq!(p.step(true).step(false), p);
        }
        for l in Loudness::ALL {
            assert_eq!(Loudness::parse(l.key()), Some(l));
        }
    }
}

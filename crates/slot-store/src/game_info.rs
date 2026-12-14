//! Who made a game and when: `Saves/gameinfo.txt`, made on a computer (rg-sp/tools/make_gameinfo.py)
//! from Archive's write-ups, Wikipedia and the libretro database. slot prints it on a game's play
//! report.
//!
//! ```text
//! GBA/Legend of Zelda, The - The Minish Cap (USA)<TAB>developer=Flagship<TAB>publisher=Nintendo<TAB>released=2004-11-04<TAB>genre=Action-adventure
//! ```
//!
//! `released` is the first release anywhere: `YYYY-MM-DD`, `YYYY-MM` or `YYYY`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::Platform;

pub const GAME_INFO_FILE: &str = "gameinfo.txt";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameInfo {
    pub developer: Option<String>,
    pub publisher: Option<String>,
    /// (year, month 1-12 or 0, day or 0)
    pub released: Option<(u16, u8, u8)>,
    pub genre: Option<String>,
}

impl GameInfo {
    /// "Nov 2004", "1992" — the date as the receipt prints it.
    pub fn released_text(&self) -> Option<String> {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let (y, m, _) = self.released?;
        Some(match m {
            1..=12 => format!("{} {y}", MONTHS[usize::from(m) - 1]),
            _ => y.to_string(),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.developer.is_none()
            && self.publisher.is_none()
            && self.released.is_none()
            && self.genre.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameInfoTable {
    games: HashMap<String, GameInfo>,
}

pub fn game_info_path(root: &Path) -> PathBuf {
    root.join("Saves").join(GAME_INFO_FILE)
}

fn date(v: &str) -> Option<(u16, u8, u8)> {
    let mut parts = v.split('-');
    let y: u16 = parts
        .next()?
        .parse()
        .ok()
        .filter(|y| (1970..=2100).contains(y))?;
    let m: u8 = parts
        .next()
        .and_then(|m| m.parse().ok())
        .filter(|m| (1..=12).contains(m))
        .unwrap_or(0);
    let d: u8 = match m {
        0 => 0,
        _ => parts
            .next()
            .and_then(|d| d.parse().ok())
            .filter(|d| (1..=31).contains(d))
            .unwrap_or(0),
    };
    Some((y, m, d))
}

impl GameInfoTable {
    pub fn get(&self, platform: Platform, stem: &str) -> Option<&GameInfo> {
        self.games
            .get(&format!("{}/{stem}", platform.hardware().dir_name()))
    }

    pub fn len(&self) -> usize {
        self.games.len()
    }

    pub fn is_empty(&self) -> bool {
        self.games.is_empty()
    }

    pub fn parse(text: &str) -> GameInfoTable {
        let mut games = HashMap::new();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let mut fields = line.split('\t');
            let Some(name) = fields.next().filter(|n| n.contains('/')) else {
                continue;
            };
            let mut g = GameInfo::default();
            for field in fields {
                let Some((k, v)) = field.split_once('=') else {
                    continue;
                };
                let text = Some(v.trim().to_string()).filter(|t| !t.is_empty());
                match k {
                    "developer" => g.developer = text,
                    "publisher" => g.publisher = text,
                    "released" => g.released = date(v.trim()),
                    "genre" => g.genre = text,
                    _ => {}
                }
            }
            if !g.is_empty() {
                games.insert(name.to_string(), g);
            }
        }
        GameInfoTable { games }
    }
}

/// The card's table; empty when there's no file.
pub fn read_game_info(root: &Path) -> GameInfoTable {
    std::fs::read_to_string(game_info_path(root))
        .map(|t| GameInfoTable::parse(&t))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# details\nGBA/Minish (USA)\tdeveloper=Flagship\tpublisher=Nintendo\treleased=2004-11-04\tgenre=Action-adventure\nGB/Tetris\treleased=1989\nGB/Nothing\tgenre=\nbad line\n";

    #[test]
    fn a_line_reads_into_details() {
        let t = GameInfoTable::parse(TEXT);
        let g = t.get(Platform::Gba, "Minish (USA)").unwrap();
        assert_eq!(g.developer.as_deref(), Some("Flagship"));
        assert_eq!(g.publisher.as_deref(), Some("Nintendo"));
        assert_eq!(g.genre.as_deref(), Some("Action-adventure"));
        assert_eq!(g.released, Some((2004, 11, 4)));
        assert_eq!(g.released_text().as_deref(), Some("Nov 2004"));
        assert_eq!(t.len(), 2, "a line with nothing in it is skipped");
    }

    #[test]
    fn a_bare_year_reads_as_a_year() {
        let t = GameInfoTable::parse(TEXT);
        let g = t.get(Platform::Gb, "Tetris").unwrap();
        assert_eq!(g.released, Some((1989, 0, 0)));
        assert_eq!(g.released_text().as_deref(), Some("1989"));
    }

    #[test]
    fn gba_video_finds_gba_details() {
        let t = GameInfoTable::parse(TEXT);
        assert!(t.get(Platform::Gbav, "Minish (USA)").is_some());
    }
}

//! Which button sound a press has earned. Instead of every page asking for its own sounds, the
//! app is looked at before and after the press: what moved, opened, closed or changed decides.
//! A press that did nothing stays silent.

use slot_input::{Action, Btn};

use crate::audio::UiSound;

/// How a paused game's pages are named. Other ways into and out of a game (a cart going in,
/// the lid) have sounds of their own, or none.
pub const PAUSE: &str = "pause";

/// What's on screen, as far as a button sound cares.
#[derive(Clone, PartialEq, Debug)]
pub struct UiMark {
    /// Which page is up.
    pub place: String,
    /// Where the cursor is on it.
    pub cursor: String,
    pub shelf: usize,
    pub cart: usize,
    pub carts: usize,
    pub turned: bool,
    /// The settings that a menu or a favourite can change.
    pub settings: String,
    /// The shelf, a menu or a page: not a running game, nor a cart on its way in or out.
    pub quiet: bool,
}

pub fn earned(before: &UiMark, after: &UiMark, action: Action) -> Option<UiSound> {
    if !before.quiet || !after.quiet {
        // into or out of a paused game's menu
        return match (before.quiet, after.quiet) {
            (false, true) if after.place.starts_with(PAUSE) => Some(UiSound::Open),
            (true, false) if before.place.starts_with(PAUSE) => Some(UiSound::Back),
            _ => None,
        };
    }
    if before.turned != after.turned {
        return Some(match after.turned {
            true => UiSound::Flip,
            false => UiSound::FlipBack,
        });
    }
    if before.place != after.place {
        return Some(match opens(action) {
            true => UiSound::Open,
            false => UiSound::Back,
        });
    }
    if before.shelf != after.shelf {
        return Some(UiSound::Shelf);
    }
    if before.cart != after.cart {
        let by = before.cart.abs_diff(after.cart);
        let round = before.carts > 0 && by == before.carts - 1;
        return Some(match by <= 1 || round {
            true => UiSound::Move,
            false => UiSound::Jump,
        });
    }
    // a value that changes under the cursor beats the cursor: the wallpaper's row moves, say
    if before.settings != after.settings {
        return Some(UiSound::Change);
    }
    (before.cursor != after.cursor).then_some(UiSound::Move)
}

/// B and the other ways out go back; everything else that changes the page goes in.
fn opens(action: Action) -> bool {
    !matches!(action, Action::GbaDown(Btn::B))
}

//! Where the line stands without moving the page (ADR 11213).
//!
//! The line stands at the top of the page's area. Giving it a row of its own there makes the area
//! shorter, which moves the page or draws it at another size, and a page that jumps while one reads is
//! what ADR 10759 forbids. So **the row is given and taken back only when the page moves anyway**: at a
//! turned page, a turned view, a scroll, a zoom, another size of the window or another document. Until then
//!
//! - a line that comes lies over what is at the top of the area, as the page scrolled by that much
//!   would, and the first scroll brings the page out from under it;
//! - a line that goes leaves its row empty.
//!
//! A document that will have something to say is known by what opening it read
//! ([`viewer_core::Viewer::may_have_something_to_say`]), so its row is there before page one is drawn,
//! and its line comes to a place kept for it: nothing moves and nothing is covered.

use viewer_core::Command;

/// The row the line has of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Room {
    /// By how many device pixels the page's area is shorter.
    row: u32,
    /// The room the page's area and the row have together, as [`Self::another_size`] was last told it:
    /// width, height, and the scale's bits.
    whole: Option<(u32, u32, u32)>,
}

/// The page's area takes another height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct Change {
    /// How tall the row is now, in device pixels.
    pub row: u32,
    /// By how much it grew. A page being scrolled at this moment is scrolled on by as much, so that it
    /// stays under the hand that scrolls it.
    pub by: i32,
}

impl Room {
    /// By how many device pixels the page's area is shorter by the line.
    #[must_use]
    pub const fn row(self) -> u32 {
        self.row
    }

    /// Whether a page's area of `width` by `height` device pixels stands in another room than the last
    /// did, asked once for each size: another room moves the page, as when the window grows or a panel
    /// opens beside the page, and the row's own coming and going does not. The first size is none.
    pub fn another_size(&mut self, width: u32, height: u32, scale: f32) -> bool {
        let now = (width, height.saturating_add(self.row), scale.to_bits());
        self.whole.replace(now).is_some_and(|last| last != now)
    }

    /// The page moves, or no page of the document in front was seen yet: the row is as tall as
    /// `wanted`. What that changes, if anything.
    pub fn settle(&mut self, wanted: u32) -> Option<Change> {
        if self.row == wanted {
            return None;
        }
        let was = std::mem::replace(&mut self.row, wanted);
        Some(Change {
            row: wanted,
            by: wanted.cast_signed().saturating_sub(was.cast_signed()),
        })
    }
}

/// Whether `command` moves the page under a person's eyes.
#[must_use]
pub const fn moves_the_page(command: &Command) -> bool {
    matches!(
        command,
        Command::GoTo(_)
            | Command::ShowChange(_)
            | Command::ShowComment { .. }
            | Command::Scroll { .. }
            | Command::Zoom { .. }
            | Command::RotateView(_)
            | Command::History(_)
    )
}

/// Whether `command` moves the page by a distance, so that [`Change::by`] is owed; a page that
/// is turned to or drawn at another size begins where it begins.
#[must_use]
pub const fn scrolls(command: &Command) -> bool {
    matches!(command, Command::Scroll { .. })
}

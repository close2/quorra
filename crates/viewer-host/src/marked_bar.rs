//! The small bar that comes beside words once they are marked (ADRs 10829, 11355).
//!
//! It is one more place where commands of [`ENTRIES`] stand, and has none of its own: a person who
//! never touches it loses nothing, and one who only wants to copy goes on as before, since it covers no
//! marked word, takes no keyboard, and goes as soon as the pointer does.
//!
//! A window asks [`offered`] for the buttons, tells [`MarkedBar::after_marking`] when words were
//! marked, and draws the bar at [`MarkedBar::place`] for as long as there is one.

use pdf_model::restriction::Operation;
use viewer_core::{Answer, Query};

use crate::answering::Answering;
use crate::geometry::bounds;
use crate::menu::{ENTRIES, Entry};
use crate::noting::free_of;
use crate::tools::named;

/// The commands of the bar, by their names in [`ENTRIES`], in the order they stand.
///
/// *Link* is not among them: no command makes a link of marked words.
const BAR: [&str; 7] = [
    "Highlight",
    "Underline",
    "Wavy Underline",
    "Strike Out",
    "Note",
    "Black Out…",
    "Copy",
];

/// What a screen reader calls the bar.
pub const NAME: &str = "For the marked words";

/// How far the pointer may be from the bar and the place it came at before the bar goes, in logical
/// pixels. **A choice**: more than the way to its far button, less than the way to another paragraph.
const REACH: f32 = 90.0;

/// The commands of the bar that can be done here, as indices into [`ENTRIES`]; `has` says whether the
/// window has a command at all. Empty where no words are marked, and then no bar comes.
pub fn offered(viewer: &dyn Answering, has: &dyn Fn(&Entry) -> bool) -> Vec<usize> {
    if marking(viewer).is_empty() {
        return Vec::new();
    }
    BAR.iter()
        .filter_map(|label| named(label))
        .filter(|&line| has(&ENTRIES[line]))
        .filter(|&line| {
            let asks = if ENTRIES[line].label == "Copy" {
                Operation::Extract
            } else {
                Operation::Annotate
            };
            !viewer.refuses(asks, None)
        })
        .collect()
}

/// A rectangle, `(left, top, width, height)` in device pixels of the viewport.
type Rect = (f32, f32, f32, f32);

/// The marked words' rectangles on the screen.
fn marking(viewer: &dyn Answering) -> Vec<Rect> {
    match viewer.query(Query::Selection) {
        Answer::Selected(selected) => selected.quads.into_iter().map(bounds).collect(),
        _ => Vec::new(),
    }
}

/// How the words were marked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum By {
    /// With the pointer, let go at this place.
    ThePointer((f32, f32)),
    /// With the keyboard: the bar then stays until a key or a scroll takes it away, since the pointer
    /// has nothing to do with it.
    TheKeyboard,
}

/// The bar of one document, where it is up.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MarkedBar {
    up: Option<Up>,
}

/// A bar that is up.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Up {
    at: (f32, f32),
    size: (f32, f32),
    by: By,
}

impl MarkedBar {
    /// Words were marked, or a press let go of what was marked: the bar comes beside them, or goes.
    ///
    /// `size` is the bar's, `room` the part of the page nothing of the window's lies over, both in
    /// device pixels of the viewport, and `display` the display's scale. No bar comes where it would
    /// have to cover a marked word.
    pub fn after_marking(
        &mut self,
        viewer: &dyn Answering,
        by: By,
        size: (f32, f32),
        room: Rect,
        display: f32,
    ) -> Option<(f32, f32)> {
        let mut kept = marking(viewer);
        self.up = kept.last().copied().and_then(|last| {
            let near = match by {
                By::ThePointer(at) => {
                    // Nor under the pointer, where one more press would be the bar's.
                    kept.push((at.0, at.1, 1.0, 1.0));
                    at
                }
                By::TheKeyboard => (last.0 + last.2, last.1 + last.3),
            };
            free_of(&kept, near, size, room, 6.0 * display).map(|at| Up { at, size, by })
        });
        self.place()
    }

    /// Where the bar's top left corner is, while it is up.
    #[must_use]
    pub fn place(&self) -> Option<(f32, f32)> {
        self.up.map(|up| up.at)
    }

    /// Whether `at` is on the bar.
    #[must_use]
    pub fn covers(&self, at: (f32, f32)) -> bool {
        self.up.is_some_and(|up| {
            (up.at.0..=up.at.0 + up.size.0).contains(&at.0)
                && (up.at.1..=up.at.1 + up.size.1).contains(&at.1)
        })
    }

    /// The pointer is at `at` with no button down: the bar goes where the pointer has gone away from it
    /// and from where it came. Whether it went.
    pub fn pointer_at(&mut self, at: (f32, f32), display: f32) -> bool {
        let Some(Up {
            at: (x, y),
            size,
            by: By::ThePointer(came),
        }) = self.up
        else {
            return false;
        };
        let (left, right) = (x.min(came.0), (x + size.0).max(came.0));
        let (top, bottom) = (y.min(came.1), (y + size.1).max(came.1));
        let off = |at: f32, from: f32, to: f32| (from - at).max(at - to).max(0.0);
        let away = off(at.0, left, right).hypot(off(at.1, top, bottom)) > REACH * display;
        away && self.put_away()
    }

    /// The bar goes: Escape, a scroll, a press, a command. Whether it was up, so that Escape takes one
    /// step at a time.
    pub fn put_away(&mut self) -> bool {
        self.up.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar comes beside what is marked and covers none of it, nor what lies over the page's top, and
    /// goes with the pointer.
    #[test]
    fn the_bar_goes_with_the_pointer_and_a_keyboards_does_not() {
        let mut bar = MarkedBar {
            up: Some(Up {
                at: (100.0, 100.0),
                size: (200.0, 40.0),
                by: By::ThePointer((90.0, 160.0)),
            }),
        };
        assert!(bar.covers((150.0, 120.0)) && !bar.covers((150.0, 141.0)));
        assert!(!bar.pointer_at((150.0, 200.0), 1.0));
        assert!(!bar.pointer_at((380.0, 120.0), 1.0));
        assert!(bar.pointer_at((150.0, 300.0), 1.0));
        assert_eq!(bar.place(), None);
        assert!(!bar.put_away());

        bar.up = Some(Up {
            at: (100.0, 100.0),
            size: (200.0, 40.0),
            by: By::TheKeyboard,
        });
        assert!(!bar.pointer_at((900.0, 900.0), 1.0));
        assert!(bar.put_away());
    }
}

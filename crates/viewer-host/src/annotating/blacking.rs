//! *Black Out…* in the hand: words are marked by a drag over them, and a place by a frame drawn round it
//! (ADR 11410).
//!
//! A press on words marks words, as a pen does; a press beside them draws a frame, and so does one with
//! Ctrl held, for words that are part of a picture. Without a pointer Enter puts a frame on the page,
//! the arrows move it, Shift with them sizes it, and Enter again marks what it holds.

use viewer_core::{Answer, Command, Edit, Marking, PointerAction, Query, Selection};

use pdf_model::view::MarkFill;

use super::{Annotating, Placed, State, box_in_the_middle};
use crate::answering::Answering;
use crate::keys::{Key, Modifiers};

/// What a window says as *Black Out…* is taken into the hand.
pub const BLACK_OUT_IN_THE_HAND: &str = "Drag over words, or draw a frame round something else: with Ctrl also round words. Enter gives a \
     frame for the arrow keys. Escape puts the tool down.";

/// What a window says as Enter puts the frame on the page.
pub const FRAME_BY_KEY: &str = "The arrow keys move the frame, with Shift they change its size. Enter \
                                marks what is in it, Escape gives it up.";

/// How far an arrow key moves the frame or its corner, in the page's own units: a sixth of an inch, so
/// that a few presses go from one line to the next.
const STEP: f32 = 12.0;

/// Where the tool is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Blacking {
    /// Nothing is begun.
    Ready,
    /// Words are being marked, from here.
    Words((f32, f32)),
    /// A frame is being drawn, from here to where the pointer is.
    Drawn((f32, f32), (f32, f32)),
    /// A frame the keyboard moves, from its left top corner to its right bottom one.
    ByKey((f32, f32), (f32, f32)),
}

impl Blacking {
    /// The frame, where there is one.
    pub(super) const fn frame(self) -> Option<((f32, f32), (f32, f32))> {
        match self {
            Self::Drawn(from, to) | Self::ByKey(from, to) => Some((from, to)),
            Self::Ready | Self::Words(_) => None,
        }
    }

    /// Where the drag that is on began.
    pub(super) const fn began(self) -> Option<(f32, f32)> {
        match self {
            Self::Words(from) | Self::Drawn(from, _) => Some(from),
            Self::Ready | Self::ByKey(..) => None,
        }
    }

    /// One pointer event: where the tool is then, and what the window does. `held` is whether Ctrl is
    /// down, and what is painted over a mark.
    pub(super) fn pointer(
        self,
        viewer: &dyn Answering,
        at: (f32, f32),
        action: PointerAction,
        (ctrl, fill): (bool, MarkFill),
    ) -> (Self, Placed) {
        match (self, action) {
            // The page is told where the pointer is, so that a mark under it shows what will stand there.
            (_, PointerAction::Moved) => (self, Placed::Page),
            (_, PointerAction::Pressed) => {
                let on_words = matches!(viewer.query(Query::TextAt(at)), Answer::OverText(true));
                if on_words && !ctrl {
                    (Self::Words(at), Placed::Taken)
                } else {
                    (Self::Drawn(at, at), Placed::Taken)
                }
            }
            (Self::Words(from), PointerAction::Dragged) => {
                (self, Placed::BlackedOut(vec![between(from, at)]))
            }
            // A press let go where it was marks nothing, and what was marked before is let go of.
            (Self::Words(from), PointerAction::Released) if from == at => {
                (Self::Ready, Placed::BlackedOut(vec![nothing_selected()]))
            }
            (Self::Words(from), PointerAction::Released) => {
                let mut send = vec![between(from, at)];
                send.extend(the_selected(fill));
                (Self::Ready, Placed::BlackedOut(send))
            }
            (Self::Drawn(from, _), PointerAction::Dragged) => {
                (Self::Drawn(from, at), Placed::Arranged(None))
            }
            (Self::Drawn(from, _), PointerAction::Released) => {
                let send = if from == at {
                    Vec::new()
                } else {
                    vec![area(from, at, fill)]
                };
                (Self::Ready, Placed::BlackedOut(send))
            }
            (Self::Ready | Self::ByKey(..), PointerAction::Dragged | PointerAction::Released) => {
                (self, Placed::Taken)
            }
        }
    }
}

/// The words from one point to another, marked as a drag marks them.
const fn between(from: (f32, f32), to: (f32, f32)) -> Command {
    Command::Select(Selection::Between { from, to })
}

/// No words marked any more.
const fn nothing_selected() -> Command {
    Command::Select(Selection::None)
}

/// The rectangle between two points, marked to be blacked out.
const fn area(from: (f32, f32), to: (f32, f32), fill: MarkFill) -> Command {
    Command::Edit(Edit::Redact {
        at: Marking::Area { from, to },
        fill,
    })
}

/// The selected words marked to be blacked out, and selected no longer.
#[must_use]
pub const fn the_selected(fill: MarkFill) -> [Command; 2] {
    [
        Command::Edit(Edit::Redact {
            at: Marking::Selected,
            fill,
        }),
        nothing_selected(),
    ]
}

/// What a key does to the tool in the hand.
#[derive(Debug)]
pub enum Keyed {
    /// A frame came, moved or changed its size: [`Annotating::outline`] is drawn again.
    Framed {
        /// Whether it came with this key, which is when the window says [`FRAME_BY_KEY`].
        came: bool,
    },
    /// What the frame holds is marked: send this.
    Marks(Command),
    /// The viewer has not said where a frame can stand: the key is decided again when it has.
    NotYet,
}

impl Annotating {
    /// *Black Out…* chosen with no words marked: it is taken into the hand, or put down.
    ///
    /// Answers the sentence the window says.
    pub fn toggle_black_out(&mut self) -> &'static str {
        self.kept = false;
        if self.blacks_out() {
            self.state = State::Idle;
            return crate::tools::PUT_DOWN;
        }
        self.state = State::BlackingOut(Blacking::Ready);
        BLACK_OUT_IN_THE_HAND
    }

    /// Whether *Black Out…* is in the hand.
    #[must_use]
    pub const fn blacks_out(&self) -> bool {
        matches!(self.state, State::BlackingOut(_))
    }

    /// What is painted over the places marked from now on.
    #[must_use]
    pub const fn fill(&self) -> MarkFill {
        self.fill
    }

    /// Another colour for the places marked from now on.
    pub const fn fill_with(&mut self, fill: MarkFill) {
        self.fill = fill;
    }

    /// Whether Ctrl is down, before each event of the pointer: with it a frame is drawn over words too.
    pub const fn hold_ctrl(&mut self, ctrl: bool) {
        self.ctrl = ctrl;
    }

    /// A key while *Black Out…* is in the hand, in a window that shows `viewport` of the page. `None`
    /// where the tool has no use for it and it keeps its other meanings.
    pub fn key(
        &mut self,
        viewer: &dyn Answering,
        viewport: (u32, u32),
        key: Key,
        held: Modifiers,
    ) -> Option<Keyed> {
        let State::BlackingOut(blacking) = self.state else {
            return None;
        };
        if held.ctrl || held.alt {
            return None;
        }
        match blacking {
            Blacking::Ready if key == Key::Enter && !held.shift => {
                let Ok(place) = box_in_the_middle(viewer, viewport) else {
                    return Some(Keyed::NotYet);
                };
                let (from, to) = place?;
                self.state = State::BlackingOut(Blacking::ByKey(from, to));
                Some(Keyed::Framed { came: true })
            }
            Blacking::ByKey(from, to) if key == Key::Enter && !held.shift => {
                self.state = State::BlackingOut(Blacking::Ready);
                Some(Keyed::Marks(area(from, to, self.fill)))
            }
            Blacking::ByKey(from, to) => {
                let step = STEP * page_scale(viewer);
                let (across, down) = match key {
                    Key::Left => (-step, 0.0),
                    Key::Right => (step, 0.0),
                    Key::Up => (0.0, -step),
                    Key::Down => (0.0, step),
                    _ => return None,
                };
                let (from, to) = moved((from, to), (across, down), held.shift, viewport);
                self.state = State::BlackingOut(Blacking::ByKey(from, to));
                Some(Keyed::Framed { came: false })
            }
            _ => None,
        }
    }
}

/// How many device pixels one of the page's own units takes, for the page that is current.
fn page_scale(viewer: &dyn Answering) -> f32 {
    let Answer::Page { index, .. } = viewer.query(Query::CurrentPage) else {
        return 1.0;
    };
    match viewer.query(Query::PageGeometry(index)) {
        Answer::Geometry(page) => page.scale,
        _ => 1.0,
    }
}

/// The frame moved by `by`, or its right bottom corner alone where it is `sized`. It stays in what the
/// window shows, and as wide and high as a hair at least.
fn moved(
    (from, to): ((f32, f32), (f32, f32)),
    by: (f32, f32),
    sized: bool,
    viewport: (u32, u32),
) -> ((f32, f32), (f32, f32)) {
    let one = |from: f32, to: f32, by: f32, room: u32| {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a viewport's side in pixels, which is thousands"
        )]
        let room = room as f32;
        if sized {
            (from, (to + by).min(room).max(from + 1.0))
        } else {
            let by = by.min(room - to).max(-from);
            (from + by, to + by)
        }
    };
    let (left, right) = one(from.0, to.0, by.0, viewport.0);
    let (top, bottom) = one(from.1, to.1, by.1, viewport.1);
    ((left, top), (right, bottom))
}

#[cfg(test)]
mod tests {
    use super::moved;

    /// The frame goes no further than what is seen, keeps its size as it moves, and has a size however
    /// often it is made smaller.
    #[test]
    fn a_frame_moved_by_key_stays_in_sight() {
        let frame = ((10.0, 10.0), (60.0, 30.0));
        let view = (100, 100);
        assert_eq!(
            moved(frame, (20.0, 0.0), false, view),
            ((30.0, 10.0), (80.0, 30.0))
        );
        assert_eq!(
            moved(frame, (90.0, -90.0), false, view),
            ((50.0, 0.0), (100.0, 20.0))
        );
        assert_eq!(
            moved(frame, (90.0, -90.0), true, view),
            ((10.0, 10.0), (100.0, 11.0))
        );
    }
}

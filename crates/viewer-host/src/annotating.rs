//! What a press on the page means while a person is putting an annotation on it: §12.5.6.6's free
//! text, drawn as a rectangle, and §12.5.6.15's file attachment, placed at a point.
//!
//! Both are gestures the core cannot see as such. `viewer_core::Edit::FreeText` takes the two
//! corners of a drag and `viewer_core::AttachHome::Page` a point, and between the key that arms the
//! gesture and the release that finishes it the presses belong to the gesture rather than to the
//! text selection. That is a state, and the two toolkit windows keep it here so that they keep it
//! alike (review 2392-Q08, ADR 4148); `quorra` keeps its own, because its editor is drawn on its own
//! page.
//!
//! **A press on a free text annotation is the way back into it**, the file's own as well as
//! one this session added: `viewer_core::Query::FreeTextAt` answers for both, where the page now
//! shows them, so the press is taken for typing exactly where typing can do something.
//!
//! **An annotation already on the page is taken hold of in a mode of its own** (`e`, ADR 8389):
//! a press there is otherwise the annotation's — a link followed, a note's window opened — so the
//! press that selects one cannot be the ordinary press. While the mode is on, a press on an
//! annotation holds it and its handles are drawn; a drag from inside it is
//! `viewer_core::Edit::Move`, a drag from a corner handle is `viewer_core::Edit::Resize` with the
//! opposite corner kept, and Delete is `viewer_core::Edit::Delete`. Which annotation is under the
//! pointer, and where the held one now is, are `viewer_core::Query::Annotation`'s answers; what a
//! move or a resize does to the appearance, and whether Table 167's `Locked` lets it, are the
//! core's.
//!
//! **The answers are asked of an [`Answering`], not of a `Viewer`** (ADR 8397), so that the confined
//! window, whose viewer is across a pipe, keeps the same state with the answers its worker sent:
//! one gesture, whichever side of the boundary the document is on.

mod blacking;
mod colours;
mod in_a_window;

pub use blacking::{BLACK_OUT_IN_THE_HAND, FRAME_BY_KEY, Keyed, the_selected};
pub use colours::{Colours, colours_of};
pub use in_a_window::{
    Pointed, box_by_key, carry_out, delete_the_held, held_outline, pointed, tool_key, type_at,
};

use pdf_model::view::MarkFill;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, AttachHome, Command, Edit, Holding, PointerAction, Query};

use crate::answering::{Answering, NotYet};
use crate::attaching::Chosen;
use blacking::Blacking;

/// The colour a free text annotation's text is written in when a window creates one, as
/// `DeviceRGB` in Table 177's `/DA`.
///
/// **A choice**, and the same one the highlight's yellow is: `/DA` carries whatever a processor was
/// told and no clause states what to tell it. A dark red is what a note written on somebody else's
/// page is, and the three windows write with it alike.
pub const FREE_TEXT_INK: [f32; 3] = [0.7, 0.1, 0.1];

/// Where the gesture is.
#[derive(Debug, Default)]
pub struct Annotating {
    state: State,
    /// Whether the text box is armed again after each one drawn.
    kept: bool,
    /// What *Black Out…* paints over the places it marks, in this document.
    fill: MarkFill,
    /// Whether Ctrl is down, as the window last said.
    ctrl: bool,
}

/// The gesture's states.
#[derive(Debug, Default)]
enum State {
    /// No gesture: a press is the page's, unless it lands on a free text annotation to retype.
    #[default]
    Idle,
    /// `t` was pressed, and the next press is a corner of the rectangle.
    FreeTextArmed,
    /// The rectangle's first corner is down, and the release is its second.
    FreeTextFrom((f32, f32)),
    /// `n` was pressed with nothing marked, and the next press is where the note goes.
    NoteArmed,
    /// A file is chosen, and the next press is where its icon goes.
    Carrying(Box<Chosen>),
    /// A press was taken; the rest of its gesture goes nowhere until the release.
    Swallowing,
    /// `e` was pressed: a press takes hold of the annotation under it, if any.
    Arranging(Option<ObjectId>),
    /// The held annotation is being dragged by its body or by a corner.
    Dragging(Drag),
    /// *Black Out…* is in the hand (ADR 11410).
    BlackingOut(Blacking),
}

/// A drag of the held annotation, in device pixels of the viewport.
#[derive(Debug, Clone, Copy)]
struct Drag {
    annotation: ObjectId,
    grip: Grip,
    /// Where the press was: a release there moved nothing, by the body or by a corner.
    pressed: (f32, f32),
    /// Where the pointer is now, for the outline drawn while the drag lasts.
    now: (f32, f32),
}

/// What a drag of the held annotation took hold of.
#[derive(Debug, Clone, Copy)]
enum Grip {
    /// Its body, from this point: `Edit::Move` from here to the release.
    Body((f32, f32)),
    /// A corner, the opposite one being this point: `Edit::Resize` spanning it and the release.
    Corner((f32, f32)),
}

/// How near a corner of the held annotation a press must be to take the corner rather than the
/// body, in device pixels; the side of the square handle a window draws there is twice this.
///
/// **A choice**: no clause sizes a handle. Large enough for a pointer to find at ordinary
/// magnification, small enough that a small annotation keeps a body to move it by.
pub const GRIP: f32 = 5.0;

/// What the window does with a pointer event while [`Annotating`] holds it.
#[derive(Debug)]
pub enum Placed {
    /// Nothing is being placed: the event is the page's, as `viewer_core::Command::Pointer`.
    Page,
    /// The gesture took the event, and there is nothing to send.
    Taken,
    /// The rectangle is drawn: send `command`, then ask [`free_text_at`] at `middle` for the
    /// annotation it made, and put the editor up on it.
    FreeTextDrawn {
        /// `Edit::FreeText` with both corners.
        command: Command,
        /// A point inside the rectangle.
        middle: (f32, f32),
    },
    /// The place of a new note: put its box up there ([`crate::noting::Noting::begin`]).
    NoteAt((f32, f32)),
    /// The file's icon is placed: send `command`, `Edit::Attach` at the press.
    Attached(Command),
    /// What is held, or where it is, changed: send `command` if there is one — `Edit::Move` or
    /// `Edit::Resize` — then draw [`Annotating::outline`] again.
    Arranged(Option<Command>),
    /// *Black Out…* marks words or a place: send these in their order, then draw
    /// [`Annotating::outline`] again.
    BlackedOut(Vec<Command>),
    /// The press landed on a free text annotation, the file's or this session's: put the editor up
    /// on it.
    Retype {
        /// The annotation, which `Edit::SetFreeText` names back.
        annotation: ObjectId,
        /// What it says now.
        text: String,
    },
}

impl Annotating {
    /// `t`: arm the free text rectangle, or put down whatever is armed.
    ///
    /// Answers the sentence the window says, since the mode changes nothing on the screen.
    pub fn toggle_free_text(&mut self) -> &'static str {
        self.kept = false;
        match self.state {
            State::Idle
            | State::NoteArmed
            | State::Swallowing
            | State::Arranging(_)
            | State::BlackingOut(_)
            | State::Dragging(_) => {
                self.state = State::FreeTextArmed;
                TOOL_IN_THE_HAND
            }
            State::Carrying(_) => {
                self.state = State::Idle;
                "not attaching that file after all"
            }
            State::FreeTextArmed | State::FreeTextFrom(_) => {
                self.state = State::Idle;
                "The tool is put down."
            }
        }
    }

    /// `n` with nothing marked: the next press places a note; or whatever is armed is put down.
    ///
    /// Answers the sentence the window says.
    pub fn toggle_note(&mut self) -> &'static str {
        self.kept = false;
        if matches!(self.state, State::NoteArmed) {
            self.state = State::Idle;
            return "The tool is put down.";
        }
        self.state = State::NoteArmed;
        crate::noting::TOOL_IN_THE_HAND
    }

    /// Whether the *Note* tool is in the hand.
    #[must_use]
    pub const fn places_a_note(&self) -> bool {
        matches!(self.state, State::NoteArmed)
    }

    /// `e`: start taking hold of annotations on the page, or stop.
    ///
    /// Answers the sentence the window says. Replaces whatever else was armed, because the person
    /// has just asked for this instead.
    pub fn toggle_arranging(&mut self) -> &'static str {
        if matches!(self.state, State::Arranging(_) | State::Dragging(_)) {
            self.state = State::Idle;
            "The tool is put down."
        } else {
            self.state = State::Arranging(None);
            "Click a comment on the page to hold it: drag it to move it, a corner to change its size, \
             Delete to take it away. Escape puts the tool down."
        }
    }

    /// Takes hold of `annotation`, as a press on it while arranging does, and starts the mode where it
    /// was not on: it was pointed at in a menu.
    ///
    /// Answers the sentence the window says. Replaces whatever else was armed.
    pub fn hold(&mut self, annotation: ObjectId) -> &'static str {
        self.state = State::Arranging(Some(annotation));
        "Drag it to move it, a corner to change its size. Delete takes it away. Escape puts the \
         tool down."
    }

    /// Whether annotations are being taken hold of, which is what decides that Escape lets go.
    #[must_use]
    pub const fn is_arranging(&self) -> bool {
        matches!(self.state, State::Arranging(_) | State::Dragging(_))
    }

    /// Escape while arranging: let go of the held annotation and leave the mode. `false` where
    /// the mode was not on, so that the key keeps its other meanings.
    pub fn let_go(&mut self) -> bool {
        let arranging = self.is_arranging();
        if arranging {
            self.state = State::Idle;
        }
        arranging
    }

    /// Delete: the edit that deletes the held annotation, with its popup and its replies, or
    /// `None` where nothing is held. The mode stays on with nothing held.
    ///
    /// **One held on a page no longer placed is let go of and not deleted**: it has no
    /// [`Self::outline`], so no window shows that anything is held, and a deletion there would
    /// change work the person cannot see (ADR 9746).
    pub fn delete_held(&mut self, viewer: &dyn Answering) -> Option<Command> {
        let State::Arranging(Some(annotation)) = self.state else {
            return None;
        };
        self.state = State::Arranging(None);
        quad_of(viewer, annotation)?;
        Some(Command::Edit(Edit::Delete { annotation }))
    }

    /// The annotation held, if one is.
    #[must_use]
    pub const fn held(&self) -> Option<ObjectId> {
        match self.state {
            State::Arranging(held) => held,
            State::Dragging(drag) => Some(drag.annotation),
            _ => None,
        }
    }

    /// Whether a press at `at` would take the held annotation by its body or a corner, which needs
    /// only where it is; a press anywhere else asks what is under it.
    #[must_use]
    pub fn grips(&self, viewer: &dyn Answering, at: (f32, f32)) -> bool {
        let State::Arranging(Some(annotation)) = self.state else {
            return false;
        };
        quad_of(viewer, annotation).is_some_and(|quad| grip_at(quad, at).is_some())
    }

    /// The held annotation's outline, in device pixels of the viewport, for the window to draw
    /// with a square of side `2 × GRIP` at each corner: where it is, or while a drag lasts, where
    /// the drag would put it. `None` where nothing is held or it is on no page now placed.
    #[must_use]
    pub fn outline(&self, viewer: &dyn Answering) -> Option<[f32; 8]> {
        if let State::BlackingOut(blacking) = self.state {
            return blacking.frame().map(|(from, to)| spanned(from, to));
        }
        let (annotation, drag) = match self.state {
            State::Arranging(Some(annotation)) => (annotation, None),
            State::Dragging(drag) => (drag.annotation, Some(drag)),
            _ => return None,
        };
        let quad = quad_of(viewer, annotation)?;
        Some(match drag {
            None => quad,
            Some(Drag {
                grip: Grip::Body(from),
                now,
                ..
            }) => translated(quad, (now.0 - from.0, now.1 - from.1)),
            Some(Drag {
                grip: Grip::Corner(kept),
                now,
                ..
            }) => spanned(kept, now),
        })
    }

    /// A file chosen for a page: the next press places its icon (§12.5.6.15).
    ///
    /// Replaces whatever was armed, because the person has just asked for this instead.
    pub fn carry(&mut self, chosen: Chosen) -> String {
        let said = format!(
            "press where {} goes on the page (ISO 32000-2 §12.5.6.15); `t` puts it down",
            chosen.name
        );
        self.state = State::Carrying(Box::new(chosen));
        said
    }

    /// Whether a file is chosen and waits for its place on a page.
    #[must_use]
    pub const fn is_carrying(&self) -> bool {
        matches!(self.state, State::Carrying(_))
    }

    /// The text box, or the note, stays in the hand after each one made, until it is put down; nothing
    /// where neither is what is armed.
    pub fn keep(&mut self) {
        self.kept = matches!(self.state, State::FreeTextArmed | State::NoteArmed);
    }

    /// Escape's step back: a rectangle begun is given up and the tool stays, anything else is put
    /// down. Answers whether the tool stays.
    pub fn step_back(&mut self) -> bool {
        if matches!(self.state, State::FreeTextFrom(_)) {
            self.state = State::FreeTextArmed;
            return true;
        }
        if let State::BlackingOut(blacking) = self.state
            && blacking != Blacking::Ready
        {
            self.state = State::BlackingOut(Blacking::Ready);
            return true;
        }
        self.put_down();
        false
    }

    /// Whatever is armed or held, put down.
    pub fn put_down(&mut self) {
        self.state = State::Idle;
        self.kept = false;
    }

    /// Whether a gesture is armed, which is what a window shows in its pointer's shape.
    #[must_use]
    pub const fn is_armed(&self) -> bool {
        matches!(
            self.state,
            State::FreeTextArmed
                | State::FreeTextFrom(_)
                | State::NoteArmed
                | State::Carrying(_)
                | State::Arranging(_)
                | State::Dragging(_)
                | State::BlackingOut(_)
        )
    }

    /// Whether the *Text Box* tool is in the hand with no corner put down yet, which is when Enter
    /// makes a box ([`box_in_the_middle`]).
    #[must_use]
    pub const fn draws_a_box(&self) -> bool {
        matches!(self.state, State::FreeTextArmed)
    }

    /// The place of the page that an event at `at` is about to be made into something of, where the
    /// gesture would do that: what stands there has to be what the person sees. A drag's release is
    /// about where the drag began.
    #[must_use]
    pub fn takes(
        &self,
        viewer: &dyn Answering,
        at: (f32, f32),
        action: PointerAction,
    ) -> Option<(f32, f32)> {
        match (&self.state, action) {
            (State::Idle | State::Swallowing, PointerAction::Pressed) => {
                free_text_at(viewer, at).map(|_| at)
            }
            (_, PointerAction::Pressed) => Some(at),
            (State::FreeTextFrom(from), PointerAction::Released) => Some(*from),
            (State::Dragging(drag), PointerAction::Released) => Some(drag.pressed),
            (State::BlackingOut(blacking), PointerAction::Released) => blacking.began(),
            _ => None,
        }
    }

    /// Whether an event at `at` goes to the gesture, or may: everything does while it is armed or holds
    /// something, and otherwise a press that stands on a free text annotation.
    #[must_use]
    pub fn may_take(&self, viewer: &dyn Answering, at: (f32, f32), action: PointerAction) -> bool {
        action != PointerAction::Moved
            && (self.is_armed() || self.takes(viewer, at, action).is_some())
    }

    /// An event that [`Self::takes`] a place was not carried out, because the place has gone. A press
    /// on a free text annotation is swallowed to its release; a drag is over, and what it held is held
    /// where it was; whatever else is armed stays armed for the next press.
    pub fn pass_over(&mut self, action: PointerAction) {
        match self.state {
            State::Idle if action == PointerAction::Pressed => self.state = State::Swallowing,
            State::FreeTextFrom(_) => self.state = State::Idle,
            _ => self.end_the_drag(),
        }
    }

    /// The button's release will not come here: the tab was left while it was down, or another press
    /// came first. What the drag was for stays on — the rectangle to be drawn, the annotation held —
    /// and nothing follows the pointer any more.
    pub fn end_the_drag(&mut self) {
        match self.state {
            State::FreeTextFrom(_) => self.state = State::FreeTextArmed,
            State::Dragging(drag) => self.state = State::Arranging(Some(drag.annotation)),
            State::Swallowing => self.state = State::Idle,
            State::BlackingOut(_) => self.state = State::BlackingOut(Blacking::Ready),
            _ => {}
        }
    }

    /// One pointer event at `at`, in device pixels of the viewport, before the page sees it.
    pub fn pointer(
        &mut self,
        viewer: &dyn Answering,
        at: (f32, f32),
        action: PointerAction,
    ) -> Placed {
        let pressed = matches!(action, PointerAction::Pressed);
        let released = matches!(action, PointerAction::Released);
        if pressed {
            self.end_the_drag();
        }
        match std::mem::take(&mut self.state) {
            State::Idle if pressed => match free_text_at(viewer, at) {
                Some((annotation, text)) => {
                    self.state = State::Swallowing;
                    Placed::Retype { annotation, text }
                }
                None => Placed::Page,
            },
            State::Idle => Placed::Page,
            State::FreeTextArmed if pressed => {
                self.state = State::FreeTextFrom(at);
                Placed::Taken
            }
            State::NoteArmed if pressed => {
                self.state = if self.kept {
                    State::NoteArmed
                } else {
                    State::Swallowing
                };
                Placed::NoteAt(at)
            }
            // The mode ends with the release whether or not the rectangle has an area: the core
            // makes nothing of one that does not, and a mode left armed would seem stuck — unless
            // the person asked for the tool to stay ([`Self::keep`]).
            State::FreeTextFrom(from) if released => {
                if self.kept {
                    self.state = State::FreeTextArmed;
                }
                Placed::FreeTextDrawn {
                    command: Command::Edit(Edit::FreeText {
                        from,
                        to: at,
                        colour: FREE_TEXT_INK,
                    }),
                    middle: (f32::midpoint(from.0, at.0), f32::midpoint(from.1, at.1)),
                }
            }
            State::Carrying(chosen) if pressed => {
                self.state = State::Swallowing;
                Placed::Attached(chosen.into_command(AttachHome::Page { at }))
            }
            State::Swallowing if released => Placed::Taken,
            State::Arranging(held) if pressed => {
                let grip = held.and_then(|annotation| {
                    let quad = quad_of(viewer, annotation)?;
                    Some((annotation, grip_at(quad, at)?))
                });
                if let Some((annotation, grip)) = grip {
                    self.state = State::Dragging(Drag {
                        annotation,
                        grip,
                        pressed: at,
                        now: at,
                    });
                    return Placed::Taken;
                }
                let under = match viewer.query(Query::Annotation(Holding::At(at))) {
                    Answer::Annotation { annotation, .. } => Some(annotation),
                    _ => None,
                };
                self.state = State::Arranging(under);
                Placed::Arranged(None)
            }
            State::Dragging(mut drag) if !released => {
                drag.now = at;
                self.state = State::Dragging(drag);
                Placed::Arranged(None)
            }
            State::Dragging(drag) => {
                self.state = State::Arranging(Some(drag.annotation));
                let annotation = drag.annotation;
                // A press that never moved changes nothing: the core would log no move for it, and a
                // corner handle pressed and let go is not a resize to wherever in the handle the
                // press fell.
                let command = match drag.grip {
                    _ if drag.pressed == at => None,
                    Grip::Body(from) => Some(Edit::Move {
                        annotation,
                        from,
                        to: at,
                    }),
                    Grip::Corner(kept) => Some(Edit::Resize {
                        annotation,
                        from: kept,
                        to: at,
                    }),
                };
                Placed::Arranged(command.map(Command::Edit))
            }
            State::BlackingOut(blacking) => {
                let (next, placed) = blacking.pointer(viewer, at, action, (self.ctrl, self.fill));
                self.state = State::BlackingOut(next);
                placed
            }
            kept => {
                self.state = kept;
                Placed::Taken
            }
        }
    }
}

/// §12.5.6.6's annotation under `at`, as the page now shows it, and what it says now, or `None`.
#[must_use]
pub fn free_text_at(viewer: &dyn Answering, at: (f32, f32)) -> Option<(ObjectId, String)> {
    match viewer.query(Query::FreeTextAt { at }) {
        Answer::FreeText {
            annotation, text, ..
        } => Some((annotation, text)),
        _ => None,
    }
}

/// A free text annotation as a window puts its editor over it.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBox {
    /// Its rectangle: left, top, width and height in device pixels of the viewport.
    pub place: (f32, f32, f32, f32),
    /// What it says now, or `None` where another annotation lies over its middle and is answered
    /// for instead.
    pub text: Option<String>,
    /// The colour of its letters, red, green and blue from nought to one, or `None` as [`Self::text`] is.
    pub ink: Option<[f32; 3]>,
}

/// Where `annotation` is and what it says, or `None` where the pages shown have it no longer: it was
/// taken away, or its page has gone out of the arrangement.
///
/// # Errors
///
/// [`NotYet`] where the viewer has not said so since the last command: what it said before is of another
/// place or of fewer letters.
pub fn text_box(viewer: &dyn Answering, annotation: ObjectId) -> Result<Option<TextBox>, NotYet> {
    let place = viewer.ask(Query::Annotation(Holding::Object(annotation)))?;
    let Answer::Annotation { quad, .. } = place else {
        return Ok(None);
    };
    let (left, top, right, bottom) = bounds(quad);
    let middle = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    let says = viewer.ask(Query::FreeTextAt { at: middle })?;
    let ink = colours::ink_of(&says, annotation);
    let text = match says {
        Answer::FreeText {
            annotation: under,
            text,
            ..
        } if under == annotation => Some(text),
        _ => None,
    };
    Ok(Some(TextBox {
        place: (left, top, right - left, bottom - top),
        text,
        ink,
    }))
}

/// Two corners of a box across from each other, in device pixels of the viewport.
pub type Corners = ((f32, f32), (f32, f32));

/// How large a box made by key is, in the page's own units: a line of some thirty letters, twice.
/// A person who wants another size drags its corner.
const BOX_BY_KEY: (f32, f32) = (200.0, 50.0);

/// The two corners of the box Enter makes while the *Text Box* tool is in the hand, in device pixels
/// of the viewport: in the middle of what `viewport` shows of the page that is current, and below a
/// box that stands there already, so that two made one after the other can both be read. `None` where
/// no page is shown.
///
/// # Errors
///
/// [`NotYet`] where the viewer has not said whether a box stands at a place this would take.
pub fn box_in_the_middle(
    viewer: &dyn Answering,
    viewport: (u32, u32),
) -> Result<Option<Corners>, NotYet> {
    let Answer::Page { index, .. } = viewer.query(Query::CurrentPage) else {
        return Ok(None);
    };
    let Answer::Geometry(page) = viewer.query(Query::PageGeometry(index)) else {
        return Ok(None);
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a viewport's and a page's sides in pixels, which are thousands"
    )]
    let ((across, down), (width, height)) = (
        (viewport.0 as f32, viewport.1 as f32),
        (page.width as f32, page.height as f32),
    );
    let (left, top) = (page.origin.0.max(0.0), page.origin.1.max(0.0));
    let (right, bottom) = (
        (page.origin.0 + width).min(across),
        (page.origin.1 + height).min(down),
    );
    if right <= left || bottom <= top {
        return Ok(None);
    }
    let half = (
        (BOX_BY_KEY.0 * page.scale).min((right - left) * 0.9) / 2.0,
        (BOX_BY_KEY.1 * page.scale).min((bottom - top) * 0.9) / 2.0,
    );
    let x = f32::midpoint(left, right);
    let first = f32::midpoint(top, bottom);
    let mut y = first;
    while matches!(
        viewer.ask(Query::FreeTextAt { at: (x, y) })?,
        Answer::FreeText { .. }
    ) {
        let next = y + half.1 * 2.2;
        if next + half.1 > bottom {
            // The page is full to its foot: the middle again, over the box that is there.
            y = first;
            break;
        }
        y = next;
    }
    Ok(Some(((x - half.0, y - half.1), (x + half.0, y + half.1))))
}

/// Where `annotation` is, in device pixels of the viewport, as the viewer said last.
fn quad_of(viewer: &dyn Answering, annotation: ObjectId) -> Option<[f32; 8]> {
    match viewer.query(Query::Annotation(Holding::Object(annotation))) {
        Answer::Annotation { quad, .. } => Some(quad),
        _ => None,
    }
}

/// The axis-aligned box around a quadrilateral's four corners, as `(left, top, right, bottom)`.
///
/// The quad is a `/Rect` carried through a page's §7.7.3.3 rotation, which is a multiple of 90
/// degrees, so on the screen it is already such a box; the corners' order follows the rotation.
fn bounds(quad: [f32; 8]) -> (f32, f32, f32, f32) {
    let corners = quad.as_chunks::<2>().0;
    corners.iter().fold(
        (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ),
        |(left, top, right, bottom), [x, y]| {
            (left.min(*x), top.min(*y), right.max(*x), bottom.max(*y))
        },
    )
}

/// What a press at `at` takes of the held annotation at `quad`: a corner within [`GRIP`], whose
/// opposite corner the resize keeps, before the body, so that a small annotation is still
/// resizable; `None` outside both.
fn grip_at(quad: [f32; 8], at: (f32, f32)) -> Option<Grip> {
    let (left, top, right, bottom) = bounds(quad);
    let near = |a: f32, b: f32| (a - b).abs() <= GRIP;
    let corner = [(left, top), (right, top), (right, bottom), (left, bottom)]
        .into_iter()
        .find(|corner| near(corner.0, at.0) && near(corner.1, at.1));
    if let Some((x, y)) = corner {
        let kept = (left + right - x, top + bottom - y);
        return Some(Grip::Corner(kept));
    }
    let inside = (left..=right).contains(&at.0) && (top..=bottom).contains(&at.1);
    inside.then_some(Grip::Body(at))
}

/// `quad` moved by `by`.
fn translated(quad: [f32; 8], by: (f32, f32)) -> [f32; 8] {
    let mut moved = quad;
    for corner in moved.as_chunks_mut::<2>().0 {
        corner[0] += by.0;
        corner[1] += by.1;
    }
    moved
}

/// The box two opposite corners span, top left first as [`viewer_core::Selected::quads`] are.
fn spanned(a: (f32, f32), b: (f32, f32)) -> [f32; 8] {
    let (left, right) = (a.0.min(b.0), a.0.max(b.0));
    let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
    [left, top, right, top, right, bottom, left, bottom]
}

/// What the window says where Delete found nothing held.
pub const NOTHING_HELD: &str = "no annotation is held: press `e`, then press the annotation to \
                                delete";

/// Said where the free text editor is accepted after another file took the front: `Edit::SetFreeText`
/// names an object, and the file in front now may have one of the same number (ADR 9603).
pub const TYPED_FOR_ANOTHER: &str =
    "the text was not set: it was typed for a document that is no longer in front";

/// What a window says as its editor goes up over a text box.
pub const TYPING: &str = "Type into the box. Every letter is on the page at once; press Escape or \
                          click beside the box to go on.";

/// What a window says as the *Text Box* tool is taken into the hand: both ways of using it, since
/// nothing on the screen shows the second.
pub const TOOL_IN_THE_HAND: &str = "Drag out a box on the page, or press Enter for one in the middle \
                                    of it, then type. Escape puts the tool down.";

/// What the window says where a rectangle made no annotation to type into.
pub const NO_FREE_TEXT: &str = "no text box was made there: a rectangle with no area \
                                or with its corners on two pages makes none, and a restriction \
                                the document asserts may be holding it (ISO 32000-2 §12.5.6.6)";

/// The edit that says what a free text annotation says.
#[must_use]
pub fn set_free_text(annotation: ObjectId, text: &str) -> Command {
    Command::Edit(Edit::SetFreeText {
        annotation,
        text: text.to_owned(),
    })
}

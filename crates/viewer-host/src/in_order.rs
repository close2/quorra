//! What a key or a click waits for, because it is made out of what the viewer holds.
//!
//! A window that has a page's read out keeps the commands that must wait for it
//! ([`crate::loading::waits`]), and until they are carried out the viewer answers as it stood before
//! them. A key on a check box, a letter typed into a field and a click on a control are each made into a
//! command *out of* such an answer: the box's value now, the field's text now, what stands under the
//! pointer now. Made too early, the command undoes what waits, or does its work on whatever has taken the
//! control's place. So a window that is about to make one has what waits done first, and asks here whether
//! this is such a key and whether what it was meant for is still there afterwards (ADR 10192).
//!
//! **And a command that waits says no word of its own about the document it is for**: an edit names a
//! field, a press a point, and whatever is in front when they are carried out has fields and points too.
//! So what waits is kept beside what it was given for ([`Behind`]), and is not carried out where that has
//! gone ([`next_due`], ADR 10262).

use std::collections::VecDeque;

use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, Command, DocumentId, Edit, InFront, PageGeometry, PointerAction, Query, Viewer,
};

use crate::{Key, Modifiers};

/// What a window says of a key, a press or a change that was made for something which is no longer there
/// once what came before it was carried out.
pub const NOT_THERE_ANY_MORE: &str = "what this was meant for is no longer there, because another \
                                      page or document came first; nothing was done";

/// The annotation §12.5.1's focus is on.
fn focus(viewer: &Viewer) -> Option<ObjectId> {
    match viewer.query(Query::Focus) {
        Answer::Focus { object, .. } => Some(object),
        _ => None,
    }
}

/// The control `key` operates as the viewer stands, by the annotation the focus is on.
fn operates(viewer: &Viewer, key: Key, held: Modifiers) -> Option<ObjectId> {
    crate::pressed(viewer, key, held).and_then(|_| focus(viewer))
}

/// What a command, a press or a key was given for: the document that was in front, and what stood on its
/// page where the command names a place or a control there.
#[derive(Debug, Clone, PartialEq)]
pub struct Given {
    /// The document.
    document: Front,
    /// What stood on the page.
    on: Option<On>,
}

/// The document a command was given for.
#[derive(Debug, Clone, PartialEq)]
enum Front {
    /// The one the viewer had in front, whose answers the command was made out of: a field's name, an
    /// object's number, a point of its page.
    Shown(Option<InFront>),
    /// The one the window had in front, which a waiting `Command::Focus` may still have to bring there:
    /// a save or an undo is made out of no answer and is meant for the tab that was chosen.
    Chosen(DocumentId),
}

/// What on the page a command was given for.
#[derive(Debug, Clone, PartialEq)]
enum On {
    /// Whatever stands at a point of the viewport.
    Place((f32, f32), Option<(usize, PageGeometry)>),
    /// A control, which has to be on the screen, and the place of the click that turned it, which has to
    /// be where it was: Table 240's `IncludeCoordinates` submits it.
    Control(ObjectId, Option<Box<Self>>),
    /// The control a key operated, where it operated one.
    Key(Key, Modifiers, Option<ObjectId>),
}

impl On {
    /// What stands at `at`.
    fn place(viewer: &Viewer, at: (f32, f32)) -> Self {
        Self::Place(at, standing_at(viewer, at))
    }

    /// Whether it is there as the viewer stands.
    fn stands(&self, viewer: &Viewer, same_document: bool) -> bool {
        match self {
            Self::Place(at, was) => standing_at(viewer, *at) == *was,
            Self::Control(widget, at) => {
                crate::form::fields(viewer)
                    .iter()
                    .flat_map(|field| &field.widgets)
                    .any(|shown| shown.annotation == *widget)
                    && at
                        .as_ref()
                        .is_none_or(|at| at.stands(viewer, same_document))
            }
            Self::Key(_, _, Some(was)) => same_document && focus(viewer) == Some(*was),
            // A key that operated nothing is the page's, and may be the control's that what waited gave
            // the focus to; not another document's.
            Self::Key(key, held, None) => same_document || operates(viewer, *key, *held).is_none(),
        }
    }
}

impl Given {
    /// What `command` is given for as the viewer stands, `chosen` being the document the window has in
    /// front. `None` is a command that does what it says whichever document it reaches: a view moved, a
    /// setting, an answer that names its own question.
    #[must_use]
    pub fn to(command: &Command, viewer: &Viewer, chosen: DocumentId) -> Option<Self> {
        let shown = |on| {
            Some(Self {
                document: Front::Shown(viewer.in_front()),
                on,
            })
        };
        match command.bare() {
            Command::Edit(edit) => match edit {
                Edit::Turn { widget, at, .. } => shown(Some(On::Control(
                    *widget,
                    at.map(|at| Box::new(On::place(viewer, at))),
                ))),
                Edit::FreeText { from: at, .. }
                | Edit::Note { at, .. }
                | Edit::Move { from: at, .. }
                | Edit::Resize { from: at, .. } => shown(Some(On::place(viewer, *at))),
                // The file was chosen for the tab in front, and nothing of the page goes into it.
                Edit::Attach { .. } => Some(Self::of_the_tab(chosen)),
                Edit::SetField { .. }
                | Edit::ChooseFile { .. }
                | Edit::Markup { .. }
                | Edit::SetFreeText { .. }
                | Edit::SetNoteText { .. }
                | Edit::Detach { .. }
                | Edit::Reply { .. }
                | Edit::State { .. }
                | Edit::Delete { .. } => shown(None),
            },
            // The release of a button is not one: it does nothing without its press, and the viewer has
            // to be told that the button is up.
            Command::Pointer {
                at,
                action: PointerAction::Pressed,
            } => shown(Some(On::place(viewer, *at))),
            // A push-button's widget is on the page; an outline's item is on none.
            Command::Activate(object) => {
                let on = On::Control(*object, None);
                shown(on.stands(viewer, true).then_some(on))
            }
            Command::CommitField { .. }
            | Command::CancelField { .. }
            | Command::OpeningList { .. }
            | Command::OpenedList { .. }
            | Command::SetGroup { .. }
            | Command::Extract { .. }
            | Command::OpenSignedRevision { .. }
            | Command::Select(_) => shown(None),
            Command::Undo | Command::Redo | Command::Save | Command::SaveRevocation => {
                Some(Self::of_the_tab(chosen))
            }
            _ => None,
        }
    }

    /// A click at a point of the viewport, which is made into a command out of what stands there.
    #[must_use]
    pub fn to_a_click(viewer: &Viewer, at: (f32, f32)) -> Self {
        Self {
            document: Front::Shown(viewer.in_front()),
            on: Some(On::place(viewer, at)),
        }
    }

    /// A key pressed on the page.
    #[must_use]
    pub fn to_a_key(viewer: &Viewer, key: Key, held: Modifiers) -> Self {
        Self {
            document: Front::Shown(viewer.in_front()),
            on: Some(On::Key(key, held, operates(viewer, key, held))),
        }
    }

    /// What is meant for the tab the window has in front.
    const fn of_the_tab(chosen: DocumentId) -> Self {
        Self {
            document: Front::Chosen(chosen),
            on: None,
        }
    }

    /// Whether what this was given for is still there: the same document in front, over the same file,
    /// with the same thing on its page.
    #[must_use]
    pub fn stands(&self, viewer: &Viewer) -> bool {
        let front = viewer.in_front();
        let same = match &self.document {
            Front::Shown(was) => *was == front,
            Front::Chosen(was) => front.is_some_and(|front| front.document() == *was),
        };
        match &self.on {
            Some(key @ On::Key(..)) => key.stands(viewer, same),
            on => same && on.as_ref().is_none_or(|on| on.stands(viewer, same)),
        }
    }
}

/// A command that waits behind a page's read, and what it was given for.
#[derive(Debug)]
pub struct Behind {
    /// The command.
    command: Command,
    /// What it was given for, or `None` where it does the same whatever is in front.
    given: Option<Given>,
}

impl Behind {
    /// `command`, given as the viewer stands now to the document `chosen` in the window's front.
    #[must_use]
    pub fn new(command: Command, viewer: &Viewer, chosen: DocumentId) -> Self {
        Self {
            given: Given::to(&command, viewer, chosen),
            command,
        }
    }

    /// The command.
    #[must_use]
    pub const fn command(&self) -> &Command {
        &self.command
    }
}

/// The next of the commands that waited, `due`, whose turn it is, or nothing; and whether one before it
/// was passed over because what it was given for has gone, which the window then says
/// ([`NOT_THERE_ANY_MORE`]) once for all that stood together.
///
/// Asked for as each is carried out and not once for all, because one of them may be what takes away
/// what the next was given for.
#[must_use]
pub fn next_due(due: &mut VecDeque<Behind>, viewer: &Viewer) -> (Option<Command>, bool) {
    let mut gone = false;
    while let Some(Behind { command, given }) = due.pop_front() {
        if given.is_none_or(|given| given.stands(viewer)) {
            return (Some(command), gone);
        }
        gone = true;
    }
    (None, gone)
}

/// Whether what waits, `behind`, is done before `key` is decided ([`crate::decide`]): the key operates
/// the control the focus is on, or moves the focus, or something waits that may change which it is.
///
/// A key that names its own work — a page turned, a letter of the key table — waits in its turn instead
/// and holds nothing up.
#[must_use]
pub fn key_waits(viewer: &Viewer, key: Key, held: Modifiers, behind: &VecDeque<Behind>) -> bool {
    if behind.is_empty() {
        return false;
    }
    let may_operate = !held.ctrl
        && matches!(
            key,
            Key::Space | Key::Enter | Key::Up | Key::Down | Key::Left | Key::Right
        );
    key == Key::Tab
        || operates(viewer, key, held).is_some()
        || (may_operate && crate::loading::holds_an_edit_up(behind))
}

/// The page under a point of the viewport and where it stands, which is what a person who presses there
/// is looking at.
fn standing_at(viewer: &Viewer, at: (f32, f32)) -> Option<(usize, PageGeometry)> {
    let Answer::Count(pages) = viewer.query(Query::PageCount) else {
        return None;
    };
    (0..pages).find_map(|page| match viewer.query(Query::PageGeometry(page)) {
        Answer::Geometry(placed) => {
            let (x, y) = (at.0 - placed.origin.0, at.1 - placed.origin.1);
            #[expect(
                clippy::cast_precision_loss,
                reason = "a page's raster in device pixels, which is thousands"
            )]
            let within =
                x >= 0.0 && y >= 0.0 && x < placed.width as f32 && y < placed.height as f32;
            within.then_some((page, placed))
        }
        _ => None,
    })
}

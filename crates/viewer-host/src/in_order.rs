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
//!
//! A command stays one that waits until it is carried out, wherever it is kept meanwhile: the drain that
//! carries out what waited holds the rest of it ([`Order`]), and one of those commands may put a read
//! out again, behind which the rest wait as what they were (ADR 10349).

use std::collections::VecDeque;

use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, Command, DocumentId, Edit, InFront, PageGeometry, PointerAction, Printing, Query,
    RestrictionScope, Viewer,
};

use crate::answering::{Answering, NotYet};
use crate::{Key, Modifiers};

/// What a window says of a key, a press or a change that was made for something which is no longer there
/// once what came before it was carried out.
pub const NOT_THERE_ANY_MORE: &str = "what this was meant for is no longer there, because another \
                                      page or document came first; nothing was done";

/// The annotation §12.5.1's focus is on.
fn focus(viewer: &dyn Answering) -> Result<Option<ObjectId>, NotYet> {
    Ok(match viewer.ask(Query::Focus)? {
        Answer::Focus { object, .. } => Some(object),
        _ => None,
    })
}

/// The control `key` operates as the viewer stands, by the annotation the focus is on, or [`NotYet`]
/// where the viewer has not said which that is.
fn operates(viewer: &dyn Answering, key: Key, held: Modifiers) -> Result<Option<ObjectId>, NotYet> {
    match crate::form::operated_by(viewer, key, held)? {
        Some(_) => focus(viewer),
        None => Ok(None),
    }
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
    /// a save or an undo is made out of no answer and is meant for the tab that was chosen, and for the
    /// file that stood in it (ADR 10374).
    Chosen(Tab),
    /// One the command names itself, in front or behind: what a server answered to a form of its file, or
    /// that its save is on the disk.
    Named(Tab),
}

/// A tab, and the file that stood in it: a tab keeps its name when another file opens in it.
#[derive(Debug, Clone, PartialEq)]
struct Tab {
    /// The name.
    document: DocumentId,
    /// The file, or nothing where none had opened yet.
    file: Option<InFront>,
}

impl Tab {
    /// `document` as it stands.
    fn of(viewer: &Viewer, document: DocumentId) -> Self {
        Self {
            document,
            file: viewer.stands_in(document),
        }
    }

    /// Whether the file is still the one in it.
    fn stands(&self, viewer: &Viewer) -> bool {
        self.file.is_none() || self.file == viewer.stands_in(self.document)
    }
}

/// What on the page a command was given for.
#[derive(Debug, Clone, PartialEq)]
enum On {
    /// Whatever stands at a point of the viewport.
    Place((f32, f32), Option<(usize, PageGeometry)>),
    /// A control, which has to be on the screen, and the place of the click that turned it, which has to
    /// be where it was: Table 240's `IncludeCoordinates` submits it.
    Control(ObjectId, Option<Box<Self>>),
    /// The control a key operated, where it operated one. [`NotYet`] is a key pressed before anybody had
    /// said whether it did: what it was meant for is never known, so it is still there on no account
    /// (ADR 10459).
    Key(Key, Modifiers, Result<Option<ObjectId>, NotYet>),
}

impl On {
    /// What stands at `at`.
    fn place(viewer: &dyn Answering, at: (f32, f32)) -> Self {
        Self::Place(at, standing_at(viewer, at))
    }

    /// Whether it is there as the viewer stands.
    fn stands(&self, viewer: &dyn Answering, same_document: bool) -> bool {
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
            Self::Key(_, _, Err(NotYet)) => false,
            Self::Key(_, _, Ok(Some(was))) => same_document && focus(viewer) == Ok(Some(*was)),
            // A key that operated nothing is the page's, and may be the control's that what waited gave
            // the focus to; not another document's.
            Self::Key(key, held, Ok(None)) => {
                same_document || operates(viewer, *key, *held) == Ok(None)
            }
        }
    }
}

impl Given {
    /// What `command` is given for as the viewer stands, `chosen` being the document the window has in
    /// front. `None` is a command that does what it says whichever document it reaches: a view moved, a
    /// setting, an answer that names its own question.
    #[must_use]
    pub fn to(command: &Command, viewer: &Viewer, chosen: DocumentId) -> Option<Self> {
        let shown = |on| Some(Self::of_the_shown(viewer, on));
        match command.bare() {
            Command::Edit(edit) => Some(Self::to_an_edit(edit, viewer, chosen)),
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
            | Command::Select(_)
            | Command::Copy
            // Names no document of its own, unlike `Command::SupplyFor`.
            | Command::Supply { .. } => shown(None),
            Command::Undo
            | Command::Redo
            | Command::Save
            | Command::SaveRevocation
            | Command::Archive(_)
            | Command::Print(Printing::Start(_))
            | Command::Restrict(RestrictionScope::Document(_)) => Some(Self::of_the_tab(viewer, chosen)),
            Command::Respond { document, .. }
            | Command::Unanswered { document }
            | Command::PolicyCopy { document, .. }
            | Command::RevocationMaterial { document, .. }
            | Command::SaveFreshCopy { document, .. }
            | Command::Written { document, .. }
            | Command::OnDisk { document } => Some(Self {
                document: Front::Named(Tab::of(viewer, *document)),
                on: None,
            }),
            // Each of the rest names its document or its question, is a setting of the window, moves
            // the view of whatever is in front, or is a clock's. A command added to the vocabulary
            // has to be placed here or above before this compiles.
            Command::Pointer { .. }
            | Command::Open { .. }
            | Command::Reopened { .. }
            | Command::Close(_)
            | Command::Focus(_)
            | Command::Beside(_)
            | Command::Present(_)
            | Command::Presented
            | Command::Tick { .. }
            | Command::Resize { .. }
            | Command::GoTo(_)
            | Command::Zoom { .. }
            | Command::Scroll { .. }
            | Command::View(_)
            | Command::History(_)
            | Command::Layout(_)
            | Command::Find(_)
            | Command::Focused(_)
            | Command::Report
            | Command::Restrict(RestrictionScope::Window(_))
            | Command::Print(_)
            | Command::Trust(_)
            | Command::Recipient(_)
            | Command::References(_)
            | Command::Audience(_)
            | Command::Clock(_)
            | Command::Author(_)
            | Command::TypingLanguage(_)
            | Command::Separations(_)
            | Command::Guidelines(_)
            | Command::NullFontSubstitute(_)
            | Command::PlaysHere(_)
            | Command::ShowsVideoHere(_)
            | Command::OpensMediaWindows(_)
            | Command::PlayingIn { .. }
            | Command::InHand { .. }
            | Command::Oversize(_)
            | Command::Scripts(_)
            | Command::SequenceBudget(_)
            | Command::MemoBudget(_)
            | Command::Keys(_)
            | Command::Delegate(_)
            | Command::InAnswerTo { .. }
            | Command::Answer { .. }
            | Command::AnswerScripts { .. }
            | Command::AnswerScript { .. }
            | Command::SupplyFor { .. }
            | Command::RenderReady { .. }
            | Command::Declined { .. } => None,
        }
    }

    /// What `edit` is given for: the document whose page or whose panels it was made out of.
    fn to_an_edit(edit: &Edit, viewer: &Viewer, chosen: DocumentId) -> Self {
        match edit {
            Edit::Turn { widget, at, .. } => Self::of_the_shown(
                viewer,
                Some(On::Control(
                    *widget,
                    at.map(|at| Box::new(On::place(viewer, at))),
                )),
            ),
            Edit::FreeText { from: at, .. }
            | Edit::Note { at, .. }
            | Edit::Move { from: at, .. }
            | Edit::Resize { from: at, .. } => {
                Self::of_the_shown(viewer, Some(On::place(viewer, *at)))
            }
            // The file was chosen for the tab in front, and nothing of the page goes into it.
            Edit::Attach { .. } => Self::of_the_tab(viewer, chosen),
            Edit::SetField { .. }
            | Edit::ChooseFile { .. }
            | Edit::Markup { .. }
            | Edit::SetFreeText { .. }
            | Edit::SetNoteText { .. }
            | Edit::Detach { .. }
            | Edit::Reply { .. }
            | Edit::State { .. }
            | Edit::Delete { .. } => Self::of_the_shown(viewer, None),
        }
    }

    /// What is meant for `on` in the document whose answers it was made out of.
    fn of_the_shown(viewer: &Viewer, on: Option<On>) -> Self {
        Self {
            document: Front::Shown(viewer.in_front()),
            on,
        }
    }

    /// A click at a point of the viewport, which is made into a command out of what stands there.
    #[must_use]
    pub fn to_a_click(viewer: &Viewer, at: (f32, f32)) -> Self {
        Self::of_the_shown(viewer, Some(On::place(viewer, at)))
    }

    /// A key pressed on the page.
    #[must_use]
    pub fn to_a_key(viewer: &Viewer, key: Key, held: Modifiers) -> Self {
        Self::of_the_shown(
            viewer,
            Some(On::Key(key, held, operates(viewer, key, held))),
        )
    }

    /// What is meant for the tab the window has in front.
    fn of_the_tab(viewer: &Viewer, chosen: DocumentId) -> Self {
        Self {
            document: Front::Chosen(Tab::of(viewer, chosen)),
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
            Front::Chosen(was) => {
                was.stands(viewer) && front.is_some_and(|front| front.document() == was.document)
            }
            Front::Named(was) => was.stands(viewer),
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

/// What [`next_due`] comes to.
#[derive(Debug)]
pub struct Due {
    /// The command whose turn it is, or nothing.
    pub command: Option<Command>,
    /// Whether one before it was passed over because what it was given for has gone, which the window
    /// then says ([`NOT_THERE_ANY_MORE`]) once for all that stood together.
    pub gone: bool,
    /// Whether one passed over was a press whose button is still down: what the pointer does until the
    /// release is the rest of a gesture that never began.
    pub button_down: bool,
}

/// The next of the commands that waited, `due`, whose turn it is.
///
/// Asked for as each is carried out and not once for all, because one of them may be what takes away
/// what the next was given for.
///
/// `behind` is what waits behind the read that is out, where one is: a command of `due` may have put it
/// out. What has to wait for that read ([`crate::loading::waits`]) goes there as it is, with what it was
/// first given for, and is asked about when its turn comes again — a save of the tab that was left is
/// not taken for one of the tab chosen since.
#[must_use]
pub fn next_due(
    due: &mut VecDeque<Behind>,
    viewer: &Viewer,
    mut behind: Option<&mut VecDeque<Behind>>,
) -> Due {
    let (mut gone, mut button_down) = (false, false);
    while let Some(next) = due.pop_front() {
        if let Some(behind) = behind.as_deref_mut()
            && crate::loading::waits(&next.command, viewer, behind)
        {
            behind.push_back(next);
            continue;
        }
        let Behind { command, given } = next;
        if given.is_none_or(|given| given.stands(viewer)) {
            return Due {
                command: Some(command),
                gone,
                button_down,
            };
        }
        gone |= !says_itself(&command);
        if let Command::Pointer { .. } = command.bare() {
            button_down = drop_the_rest_of_the_gesture(due);
        }
    }
    Due {
        command: None,
        gone,
        button_down,
    }
}

/// Whether `command` is this program's own word to the viewer and no act a person would miss: what it told
/// of went with the file it told it of.
fn says_itself(command: &Command) -> bool {
    matches!(
        command.bare(),
        Command::Unanswered { .. }
            | Command::Written { .. }
            | Command::OnDisk { .. }
            | Command::PolicyCopy { .. }
            | Command::RevocationMaterial { .. }
    )
}

/// Takes out of `due` what a press that was passed over began, and answers whether its button is still
/// down: the pointer's way to the release, which would move the end of the selection that stands from
/// before, and what was then to be done with the text selected so — marked, copied — which would be done
/// to that older selection. The release itself is told to the viewer, as every release is.
fn drop_the_rest_of_the_gesture(due: &mut VecDeque<Behind>) -> bool {
    let (mut button_down, mut selects) = (true, true);
    due.retain(|waiting| match waiting.command().bare() {
        Command::Pointer { action, .. } => match action {
            PointerAction::Dragged => !button_down,
            PointerAction::Released => {
                button_down = false;
                true
            }
            PointerAction::Pressed => {
                (button_down, selects) = (false, false);
                true
            }
            PointerAction::Moved => true,
        },
        Command::Select(_) => {
            selects = false;
            true
        }
        Command::Copy | Command::Edit(Edit::Markup { .. }) => !selects,
        _ => true,
    });
    button_down
}

/// What a window's drains hold of the commands that waited, and the gesture one of them began in vain.
///
/// A drain takes the commands that waited into its own hands and carries them out one by one, and an
/// event of one may start a drain inside it. Until the last is carried out the window still waits for
/// them — a `Command::Focus` among them has still to bring the window's document to the viewer's front —
/// and the window cannot see that in its own queues, which are empty by then (ADR 10349).
///
/// **It owns which document is in front** (ADR 10372). A window's tab moves as it is chosen and the viewer's
/// front when the `Command::Focus` is carried out, and other work of the same drain moves either. The
/// person's acts are carried out in the order they were given, and the last of them wins: a
/// `Command::Focus` that waited brings the window's tab with it, and a drain that ends with the two apart
/// brings the viewer to the window's.
#[derive(Debug, Default)]
pub struct Order {
    /// How many commands that waited the drains now running hold between them.
    in_hand: usize,
    /// A press was passed over whose button is still down.
    button_down: bool,
    /// What waited as a print job was granted, which is the document in front's: none of it is carried
    /// out while the job stands (ADR 10375).
    after_the_print: VecDeque<Behind>,
}

/// What a window holds of the front as it asks for its next command ([`Order::next`]).
#[derive(Debug, Clone, Copy)]
pub struct Window {
    /// The document whose tab is in front.
    pub front: DocumentId,
    /// Whether a print job stands.
    pub printing: bool,
}

/// What [`Order::next`] comes to.
#[derive(Debug)]
pub struct Turn {
    /// The command to carry out, or nothing.
    pub command: Option<Command>,
    /// Whether [`NOT_THERE_ANY_MORE`] is to be said.
    pub gone: bool,
    /// The document whose tab the window brings to its front before it carries the command out.
    pub front: Option<DocumentId>,
}

impl Order {
    /// Whether a drain holds a command that waited and is not carried out yet.
    #[must_use]
    pub fn holds_some(&self) -> bool {
        self.in_hand > 0 || !self.after_the_print.is_empty()
    }

    /// What waits for a print job to be over, in the order it was given.
    pub(crate) fn held_back(&self) -> impl Iterator<Item = &Behind> {
        self.after_the_print.iter()
    }

    /// The next command a drain carries out — one off its own `queue`, and where that is empty the one
    /// of `due`, which the drain holds, whose turn it is — for a window that stands as `window` says.
    /// `arrived` is what has come to its turn since and goes to the end of `due`; `behind` is as
    /// [`next_due`]'s.
    ///
    /// The drag of a press that was passed over is dropped here to its release, where it comes after.
    pub fn next(
        &mut self,
        queue: &mut VecDeque<Command>,
        due: &mut VecDeque<Behind>,
        arrived: &mut VecDeque<Behind>,
        viewer: &Viewer,
        mut behind: Option<&mut VecDeque<Behind>>,
        window: Window,
    ) -> Turn {
        let held = due.len();
        due.append(arrived);
        if window.printing {
            self.after_the_print.append(due);
        } else if !self.after_the_print.is_empty() {
            let mut first = std::mem::take(&mut self.after_the_print);
            first.append(due);
            *due = first;
        }
        let mut front = None;
        let mut gone = false;
        let mut command = None;
        while let Some(next) = queue.pop_front() {
            if !self.goes_nowhere(&next) {
                command = Some(next);
                break;
            }
        }
        if command.is_none() {
            let next = next_due(due, viewer, behind.as_deref_mut());
            self.button_down |= next.button_down;
            (command, gone) = (next.command, next.gone);
            if let Some(Command::Focus(chosen)) = &command {
                // One chosen after it has the window already, and its own turn is still to come.
                let another = due
                    .iter()
                    .chain(behind.as_deref().into_iter().flatten())
                    .any(|waiting| matches!(waiting.command(), Command::Focus(_)));
                front = (!another && *chosen != window.front).then_some(*chosen);
            }
        }
        self.in_hand = self.in_hand.saturating_sub(held).saturating_add(due.len());
        // Nothing waits and the two are apart: an arrival that was to give the front back never opened.
        if command.is_none()
            && behind.is_none()
            && !self.holds_some()
            && viewer.stands_in(window.front).is_some()
            && viewer
                .in_front()
                .is_none_or(|front| front.document() != window.front)
        {
            command = Some(Command::Focus(window.front));
        }
        Turn {
            command,
            gone,
            front,
        }
    }

    /// Whether `command` is the drag of a press that was passed over; its release ends that.
    fn goes_nowhere(&mut self, command: &Command) -> bool {
        let Command::Pointer { action, .. } = command.bare() else {
            return false;
        };
        if matches!(action, PointerAction::Pressed | PointerAction::Released) {
            self.button_down = false;
        }
        self.button_down && *action == PointerAction::Dragged
    }
}

/// Whether what waits, `behind`, is done before `key` is decided ([`crate::decide`]): the key operates
/// the control the focus is on, or moves the focus, or something waits that may change which it is.
///
/// A key that names its own work — a page turned, a letter of the key table — waits in its turn instead
/// and holds nothing up. A key whose control the viewer has not named yet waits: what is done first is
/// what brings the answer (ADR 10459).
#[must_use]
pub fn key_waits(
    viewer: &dyn Answering,
    key: Key,
    held: Modifiers,
    behind: &VecDeque<Behind>,
) -> bool {
    if behind.is_empty() {
        return false;
    }
    let may_operate = !held.ctrl
        && matches!(
            key,
            Key::Space | Key::Enter | Key::Up | Key::Down | Key::Left | Key::Right
        );
    key == Key::Tab
        || !matches!(crate::form::operated_by(viewer, key, held), Ok(None))
        || (may_operate && crate::loading::holds_an_edit_up(behind))
}

/// The page under a point of the viewport and where it stands, which is what a person who presses there
/// is looking at.
fn standing_at(viewer: &dyn Answering, at: (f32, f32)) -> Option<(usize, PageGeometry)> {
    shown(viewer).into_iter().find(|(_, placed)| {
        let (x, y) = (at.0 - placed.origin.0, at.1 - placed.origin.1);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a page's raster in device pixels, which is thousands"
        )]
        let within = x >= 0.0 && y >= 0.0 && x < placed.width as f32 && y < placed.height as f32;
        within
    })
}

/// The pages on the screen and where each stands, in page order, asked about no other page: behind a
/// pipe each question may be a wait, and a book has a thousand pages (ADR 10459).
///
/// Table 29's arrangements show consecutive pages, the current one among them, so the question goes out
/// from there until a page is not shown. That finds every one while a read is out, because the viewer
/// places every page of the arrangement then. At other times it places those it has read, which may
/// leave a gap, and [`Query::Reports`] has an entry for exactly those.
fn shown(viewer: &dyn Answering) -> Vec<(usize, PageGeometry)> {
    let Answer::Page { index, of, .. } = viewer.query(Query::CurrentPage) else {
        return Vec::new();
    };
    let placed = |page: usize| match viewer.query(Query::PageGeometry(page)) {
        Answer::Geometry(placed) => Some((page, placed)),
        _ => None,
    };
    let mut found: Vec<_> = (index..of).map_while(placed).collect();
    found.extend((0..index).rev().map_while(placed));
    if let Answer::Reports(read) = viewer.query(Query::Reports) {
        for entry in &read {
            if !found.iter().any(|(page, _)| *page == entry.page) {
                found.extend(placed(entry.page));
            }
        }
    }
    found.sort_unstable_by_key(|(page, _)| *page);
    found
}

#[cfg(test)]
mod tests;

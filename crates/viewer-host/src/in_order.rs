//! What a key or a click waits for, because it is made out of what the viewer holds.
//!
//! A window that has a page's read out keeps the commands that must wait for it
//! ([`crate::loading::waits`]), and until they are carried out the viewer answers as it stood before
//! them. A key on a check box, a letter typed into a field and a click on a control are each made into a
//! command *out of* such an answer: the box's value now, the field's text now, what stands under the
//! pointer now. Made too early, the command undoes what waits, or does its work on whatever has taken the
//! control's place (ADR 10192).
//!
//! So a window keeps such a press as it is ([`Press`]), in its turn among the commands that wait, and
//! decides it when that turn comes, where what it was meant for is still there. It never stands still for
//! it: a page may take a minute to read, and one that has kept a press for [`KEPT_FOR`] lets it go and
//! says so ([`give_up`], ADR 10734). A press kept because the viewer has not answered yet
//! ([`NotYet`]) waits in the same place for the same time.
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
use std::time::{Duration, Instant};

use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, Command, DocumentId, Edit, InFront, Marking, PageGeometry, PointerAction, Printing,
    Query, RestrictionScope,
};
use viewer_seat::Seat;

use crate::answering::{Answering, NotYet};
use crate::{Key, Modifiers, WindowAct};

/// What a window says of a key, a press or a change that was made for something which is no longer there
/// once what came before it was carried out.
pub const NOT_THERE_ANY_MORE: &str = "what this was meant for is no longer there, because another \
                                      page or document came first; nothing was done";

/// What the window says of an input a print job holds (ADR 4351).
pub const PRINT_HELD: &str = "the document is printing; this waits until the print job \
                              ends, and Escape stops a page that is drawing";

/// How long a press waits for what it is decided out of before the window gives it up and says so.
///
/// Long enough for nearly every page there is, and short enough that a person still knows which press the
/// sentence is about. No clause states a time; it is the project's choice (ADR 10734).
pub const KEPT_FOR: Duration = Duration::from_secs(1);

/// What a window says of a letter pressed on the page while an earlier press waits that may give the
/// keyboard to a control: whether the letter is a command or text is not known, so it is neither.
pub const KEYBOARD_NOT_SETTLED: &str = "the key before this one still waits for the page being read, so \
                                        this one was not used";

/// What a window says of a press it kept for [`KEPT_FOR`], `page` being the index of the one being read
/// and `None` where the viewer has not answered for another reason.
#[must_use]
pub fn given_up(page: Option<usize>) -> String {
    page.map_or_else(
        || crate::answering::NOT_ANSWERED_YET.to_owned(),
        |page| {
            format!(
                "page {} is still being read, so what was pressed was not done; try it again when \
                 the page is there",
                page.saturating_add(1)
            )
        },
    )
}

/// What became of the thing a command or a press was given for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// It is there as it was.
    There,
    /// It has gone, and [`NOT_THERE_ANY_MORE`] is said.
    Gone,
    /// The viewer has not said whether it is there, or had not said what it was
    /// ([`crate::answering::NOT_ANSWERED_YET`]).
    NotKnown,
    /// It was a press, and a print job stands, which takes no key and no click
    /// ([`PRINT_HELD`]).
    Printing,
}

impl Standing {
    /// There or gone, as `is` says.
    const fn of(is: bool) -> Self {
        if is { Self::There } else { Self::Gone }
    }

    /// Whether it is there.
    #[must_use]
    pub const fn is_there(self) -> bool {
        matches!(self, Self::There)
    }

    /// Why nothing is done, in the window's words.
    #[must_use]
    pub const fn said(self) -> Option<&'static str> {
        match self {
            Self::There => None,
            Self::Gone => Some(NOT_THERE_ANY_MORE),
            Self::NotKnown => Some(crate::answering::NOT_ANSWERED_YET),
            Self::Printing => Some(PRINT_HELD),
        }
    }
}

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
    fn of(viewer: &Seat, document: DocumentId) -> Self {
        Self {
            document,
            file: viewer.stands_in(document),
        }
    }

    /// Whether the file is still the one in it.
    fn stands(&self, viewer: &Seat) -> bool {
        self.file.is_none() || self.file == viewer.stands_in(self.document)
    }
}

/// What on the page a command was given for.
#[derive(Debug, Clone, PartialEq)]
enum On {
    /// Whatever stands at a point of the viewport, or [`NotYet`] where nobody had said what that was.
    Place((f32, f32), Result<Option<(usize, PageGeometry)>, NotYet>),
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
    fn stands(&self, viewer: &dyn Answering, same_document: bool) -> Standing {
        let known = |asked: Result<bool, NotYet>| asked.map_or(Standing::NotKnown, Standing::of);
        match self {
            Self::Place(_, Err(NotYet)) | Self::Key(_, _, Err(NotYet)) => Standing::NotKnown,
            Self::Place(at, Ok(was)) => known(standing_at(viewer, *at).map(|now| now == *was)),
            Self::Control(widget, at) => {
                let shown = viewer.ask(Query::Fields).map(|answer| {
                    matches!(answer, Answer::Fields(fields) if fields
                        .iter()
                        .flat_map(|field| &field.widgets)
                        .any(|shown| shown.annotation == *widget))
                });
                match (known(shown), at) {
                    (Standing::There, Some(at)) => at.stands(viewer, same_document),
                    (standing, _) => standing,
                }
            }
            Self::Key(_, _, Ok(Some(_))) if !same_document => Standing::Gone,
            Self::Key(_, _, Ok(Some(was))) => known(focus(viewer).map(|now| now == Some(*was))),
            // A key that operated nothing is the page's, and may be the control's that what waited gave
            // the focus to; not another document's.
            Self::Key(_, _, Ok(None)) if same_document => Standing::There,
            Self::Key(key, held, Ok(None)) => {
                known(operates(viewer, *key, *held).map(|now| now.is_none()))
            }
        }
    }

    /// Whether nobody had said what this is.
    const fn is_unknown(&self) -> bool {
        matches!(
            self,
            Self::Place(_, Err(NotYet)) | Self::Key(_, _, Err(NotYet))
        )
    }

    /// What this is as the viewer stands, for one nobody had said it of.
    fn learn(&mut self, viewer: &dyn Answering) {
        match self {
            Self::Place(at, was @ Err(NotYet)) => *was = standing_at(viewer, *at),
            Self::Key(key, held, was @ Err(NotYet)) => *was = operates(viewer, *key, *held),
            Self::Place(..) | Self::Control(..) | Self::Key(..) => {}
        }
    }
}

impl Given {
    /// What `command` is given for as the viewer stands, `chosen` being the document the window has in
    /// front. `None` is a command that does what it says whichever document it reaches: a view moved, a
    /// setting, an answer that names its own question.
    #[must_use]
    pub fn to(command: &Command, viewer: &Seat, chosen: DocumentId) -> Option<Self> {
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
                shown(on.stands(viewer, true).is_there().then_some(on))
            }
            Command::CommitField { .. }
            | Command::CancelField { .. }
            | Command::OpeningList { .. }
            | Command::OpenedList { .. }
            | Command::SetGroup { .. }
            | Command::DrawPale(_)
            | Command::Extract { .. }
            | Command::OpenSignedRevision { .. }
            | Command::OpenEarlierState { .. }
            | Command::AsSigned(_)
            | Command::Select(_)
            | Command::Copy
            // Names no document of its own, unlike `Command::SupplyFor`.
            | Command::Supply { .. } => shown(None),
            Command::Undo
            | Command::Redo
            | Command::BackTo(_)
            | Command::TakeOut(_)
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
            | Command::OpensElsewhere(_)
            | Command::ReachedBy { .. }
            | Command::Present(_)
            | Command::Presented
            | Command::Tick { .. }
            | Command::Resize { .. }
            | Command::GoTo(_)
            | Command::ShowChange(_)
            | Command::ShowComment { .. }
            | Command::Zoom { .. }
            | Command::Scroll { .. }
            | Command::View(_)
            | Command::History(_)
            | Command::Layout(_)
            | Command::RotateView(_)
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
            | Command::LayoutWhereUnstated(_)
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
    fn to_an_edit(edit: &Edit, viewer: &Seat, chosen: DocumentId) -> Self {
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
            | Edit::Resize { from: at, .. }
            | Edit::Redact {
                at: Marking::Area { from: at, .. },
                ..
            } => Self::of_the_shown(viewer, Some(On::place(viewer, *at))),
            // The file was chosen for the tab in front, and nothing of the page goes into it.
            Edit::Attach { .. } => Self::of_the_tab(viewer, chosen),
            Edit::SetField { .. }
            | Edit::ChooseFile { .. }
            | Edit::Markup { .. }
            | Edit::Redact { .. }
            // The page in front as its turn comes: a page turned and then deleted is that page.
            | Edit::Pages { .. }
            | Edit::DiscardRedactions
            | Edit::SetFreeText { .. }
            | Edit::SetNoteText { .. }
            | Edit::Detach { .. }
            | Edit::SetInformation { .. }
            | Edit::TakeOutMetadata { .. }
            | Edit::Reply { .. }
            | Edit::State { .. }
            | Edit::Comments { .. }
            | Edit::Delete { .. } => Self::of_the_shown(viewer, None),
        }
    }

    /// What is meant for `on` in the document whose answers it was made out of.
    fn of_the_shown(viewer: &Seat, on: Option<On>) -> Self {
        Self {
            document: Front::Shown(viewer.in_front()),
            on,
        }
    }

    /// A click at a point of the viewport, which is made into a command out of what stands there.
    #[must_use]
    pub fn to_a_click(viewer: &Seat, at: (f32, f32)) -> Self {
        Self::of_the_shown(viewer, Some(On::place(viewer, at)))
    }

    /// A key pressed on the page.
    #[must_use]
    pub fn to_a_key(viewer: &Seat, key: Key, held: Modifiers) -> Self {
        Self::of_the_shown(
            viewer,
            Some(On::Key(key, held, operates(viewer, key, held))),
        )
    }

    /// What is meant for the tab the window has in front.
    #[must_use]
    pub fn of_the_tab(viewer: &Seat, chosen: DocumentId) -> Self {
        Self {
            document: Front::Chosen(Tab::of(viewer, chosen)),
            on: None,
        }
    }

    /// Whether what this was given for is still there: the same document in front, over the same file,
    /// with the same thing on its page.
    #[must_use]
    pub fn stands(&self, viewer: &Seat) -> Standing {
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
            _ if !same => Standing::Gone,
            on => on
                .as_ref()
                .map_or(Standing::There, |on| on.stands(viewer, same)),
        }
    }
}

/// A press a window keeps because it cannot be decided yet: what was done, and not what it comes to,
/// which is made out of an answer the viewer cannot give before what waits has been carried out.
#[derive(Debug, Clone, PartialEq)]
pub enum Press {
    /// A key that reached the page.
    Key(Key, Modifiers),
    /// One event of the pointer that [`crate::Annotating`]'s gesture takes, at a point of the viewport.
    Pointer((f32, f32), PointerAction),
    /// An assistive technology's click at a point of the viewport, both its ends.
    Click((f32, f32)),
    /// A point of §12.9's measurement put down.
    Measure((f32, f32)),
    /// The editor put up over the text box that was drawn around a point of the viewport.
    Type((f32, f32)),
    /// A command chosen from a menu or its button, by its place in [`crate::menu::ENTRIES`].
    Chosen(usize),
    /// An act of the window's own that is made out of what the viewer holds.
    Act(WindowAct),
    /// One the window keeps itself and knows by this number: `quorra`'s, whose keys carry text.
    Own(u64),
}

impl Press {
    /// Whether it may come to a change of the document.
    #[must_use]
    pub const fn may_edit(&self) -> bool {
        match self {
            Self::Key(Key::Tab, _) | Self::Measure(_) => false,
            Self::Key(..)
            | Self::Pointer(..)
            | Self::Click(_)
            | Self::Type(_)
            | Self::Chosen(_)
            | Self::Act(_)
            | Self::Own(_) => true,
        }
    }
}

/// What waits.
#[derive(Debug)]
enum What {
    /// A command, whole.
    Command(Command),
    /// A press, not decided.
    Press(Press),
}

/// A command or a press that waits behind a page's read, and what it was given for.
#[derive(Debug)]
pub struct Behind {
    /// The command or the press.
    what: What,
    /// What it was given for, or `None` where it does the same whatever is in front.
    given: Option<Given>,
    /// When the person pressed, for one that is given up after [`KEPT_FOR`].
    pressed: Option<Instant>,
    /// Whether anything waited before it when it was kept. What a press was meant for is taken from an
    /// answer that comes later only where nothing came between.
    after: bool,
}

impl Behind {
    /// `command`, given as the viewer stands now to the document `chosen` in the window's front.
    #[must_use]
    pub fn new(command: Command, viewer: &Seat, chosen: DocumentId) -> Self {
        Self {
            given: Given::to(&command, viewer, chosen),
            what: What::Command(command),
            pressed: None,
            after: true,
        }
    }

    /// `command`, made out of what the window shows of the tab `chosen` and meant for the file in it,
    /// which a waiting `Command::Focus` may still have to bring to the viewer's front.
    #[must_use]
    pub fn for_the_tab(command: Command, viewer: &Seat, chosen: DocumentId) -> Self {
        Self {
            given: Some(Given::of_the_tab(viewer, chosen)),
            what: What::Command(command),
            pressed: None,
            after: true,
        }
    }

    /// `command`, which a press at `now` came to whole, so that it is given up as a press is.
    #[must_use]
    pub fn pressed(command: Command, viewer: &Seat, chosen: DocumentId, now: Instant) -> Self {
        Self {
            pressed: Some(now),
            ..Self::new(command, viewer, chosen)
        }
    }

    /// The command, or nothing for a press.
    #[must_use]
    pub const fn command(&self) -> Option<&Command> {
        match &self.what {
            What::Command(command) => Some(command),
            What::Press(_) => None,
        }
    }

    /// The press, or nothing for a command.
    #[must_use]
    pub const fn press(&self) -> Option<&Press> {
        match &self.what {
            What::Command(_) => None,
            What::Press(press) => Some(press),
        }
    }

    /// Whether nobody had said what this was meant for and nobody can any longer: something else was
    /// done since.
    fn is_never_known(&self) -> bool {
        self.after
            && self
                .given
                .as_ref()
                .and_then(|given| given.on.as_ref())
                .is_some_and(On::is_unknown)
    }
}

/// Keeps `press`, made at `now` and meant for `given` as the viewer stands, at the end of what waits.
///
/// Behind another press nobody knows yet what this one is meant for: a Tab moves the focus the Space
/// after it presses. That is taken down as the one before it is done ([`learn`]). The pointer's way to
/// where it is let go is one event, however many a slow page collects.
pub fn keep(behind: &mut VecDeque<Behind>, press: Press, mut given: Given, now: Instant) {
    if let Press::Pointer(_, PointerAction::Dragged) = press
        && let Some(last) = behind.back_mut()
        && matches!(
            last.press(),
            Some(Press::Pointer(_, PointerAction::Dragged))
        )
    {
        last.what = What::Press(press);
        return;
    }
    if a_press_waits(behind) {
        match &mut given.on {
            Some(On::Place(_, was)) => *was = Err(NotYet),
            Some(On::Key(_, _, was)) => *was = Err(NotYet),
            Some(On::Control(..)) | None => {}
        }
    }
    behind.push_back(Behind {
        what: What::Press(press),
        given: Some(given),
        pressed: Some(now),
        after: !behind.is_empty(),
    });
}

/// Whether a press waits that is not decided yet.
#[must_use]
pub fn a_press_waits(behind: &VecDeque<Behind>) -> bool {
    behind.iter().any(|waiting| waiting.press().is_some())
}

/// Where the pointer's button went down in a press that waits, if it has not been let go in one: what the
/// pointer does next belongs to that gesture and waits behind it.
#[must_use]
pub fn the_button_waits(behind: &VecDeque<Behind>) -> Option<(f32, f32)> {
    let mut down = None;
    for waiting in behind {
        if let Some(Press::Pointer(at, action)) = waiting.press() {
            match action {
                PointerAction::Pressed => down = Some(*at),
                PointerAction::Released => down = None,
                PointerAction::Dragged | PointerAction::Moved => {}
            }
        }
    }
    down
}

/// After a press was carried out: what the next one of `due` is meant for, where that hung on the one
/// before it.
///
/// A viewer behind a pipe has not answered by then, and says it when the next one's turn comes: that is
/// still the answer after the one before it, where nothing stands between the two.
pub fn learn(due: &mut VecDeque<Behind>, viewer: &dyn Answering) {
    let next = due
        .iter_mut()
        .enumerate()
        .find(|(_, waiting)| waiting.press().is_some());
    if let Some((at, next)) = next
        && let Some(on) = next.given.as_mut().and_then(|given| given.on.as_mut())
    {
        on.learn(viewer);
        next.after &= at > 0;
    }
}

/// Takes out of `behind` the presses that have waited for [`KEPT_FOR`] at `now`, and the presses after
/// them, which were made by somebody who took those for done. Answers what was taken, a command a press
/// had come to as `None`.
///
/// This is the one way a press leaves without its turn, and it leaves here for good: one that is said not
/// to have been done is never done later.
pub fn give_up(behind: &mut VecDeque<Behind>, now: Instant) -> Vec<Option<Press>> {
    let mut given_up = Vec::new();
    let mut a_press_went = false;
    behind.retain(|waiting| {
        let old = waiting
            .pressed
            .is_some_and(|at| now.saturating_duration_since(at) >= KEPT_FOR);
        let press = waiting.press();
        let goes = old || (a_press_went && press.is_some());
        if goes {
            a_press_went |= press.is_some();
            given_up.push(press.cloned());
        }
        !goes
    });
    given_up
}

/// When the first press of `behind` is given up, for a window that wakes for it.
#[must_use]
pub fn given_up_at(behind: &VecDeque<Behind>) -> Option<Instant> {
    behind
        .iter()
        .filter_map(|waiting| waiting.pressed)
        .min()
        .and_then(|at| at.checked_add(KEPT_FOR))
}

/// After a press was given up: moves to `due` what stood behind it and has nothing to wait for without
/// it ([`crate::loading::waits`]), such as an edit behind a turn alone.
pub fn free_the_rest(behind: &mut VecDeque<Behind>, due: &mut VecDeque<Behind>, viewer: &Seat) {
    let mut waiting = std::mem::take(behind);
    while let Some(next) = waiting.pop_front() {
        let waits = next
            .command()
            .is_none_or(|command| crate::loading::waits(command, viewer, behind));
        if waits {
            behind.push_back(next);
        } else {
            due.push_back(next);
        }
    }
}

/// What [`next_due`] comes to.
#[derive(Debug)]
pub struct Due {
    /// The command whose turn it is, or nothing.
    pub command: Option<Command>,
    /// The press whose turn it is and when it was made, where it is a press's: the window decides it now.
    pub press: Option<(Press, Instant)>,
    /// The presses before it that were passed over, for the window to end what each began.
    pub passed_over: Vec<Press>,
    /// Why what stood before it was passed over, where something was: what it was given for has gone, or
    /// was never known. The window says it ([`Standing::said`]) once for all that stood together.
    pub gone: Option<Standing>,
    /// Whether one passed over was a press whose button is still down: what the pointer does until the
    /// release is the rest of a gesture that never began.
    pub button_down: bool,
    /// Whether the viewer has not said yet whether what the next one was given for is there: it stays
    /// where it was, at the front of what waits, and is asked about again when an answer has come.
    pub not_yet: bool,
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
    viewer: &Seat,
    mut behind: Option<&mut VecDeque<Behind>>,
) -> Due {
    let (mut gone, mut button_down) = (None, false);
    let mut passed_over = Vec::new();
    while let Some(mut next) = due.pop_front() {
        if let Some(behind) = behind.as_deref_mut() {
            let waits = next.command().map_or(!behind.is_empty(), |command| {
                crate::loading::waits(command, viewer, behind)
            });
            if waits {
                behind.push_back(next);
                continue;
            }
        }
        if !next.after
            && let Some(on) = next.given.as_mut().and_then(|given| given.on.as_mut())
        {
            on.learn(viewer);
        }
        let standing = next
            .given
            .as_ref()
            .map_or(Standing::There, |given| given.stands(viewer));
        if standing.is_there() {
            let (command, press) = match next.what {
                What::Command(command) => (Some(command), None),
                What::Press(press) => {
                    let at = next.pressed.unwrap_or_else(Instant::now);
                    (None, Some((press, at)))
                }
            };
            return Due {
                command,
                press,
                passed_over,
                gone,
                button_down,
                not_yet: false,
            };
        }
        if standing == Standing::NotKnown && !next.is_never_known() {
            due.push_front(next);
            return Due {
                command: None,
                press: None,
                passed_over,
                gone,
                button_down,
                not_yet: true,
            };
        }
        match next.what {
            What::Command(command) => {
                if !says_itself(&command) {
                    gone = Some(standing);
                }
                if let Command::Pointer { .. } = command.bare() {
                    button_down = drop_the_rest_of_the_gesture(due);
                }
            }
            What::Press(press) => {
                gone = Some(standing);
                passed_over.push(press);
                learn(due, viewer);
            }
        }
    }
    Due {
        command: None,
        press: None,
        passed_over,
        gone,
        button_down,
        not_yet: false,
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
    due.retain(
        |waiting| match waiting.command().map_or(&Command::Report, Command::bare) {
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
            Command::Copy
            | Command::Edit(
                Edit::Markup { .. }
                | Edit::Redact {
                    at: Marking::Selected,
                    ..
                },
            ) => !selects,
            _ => true,
        },
    );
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
    /// The press to decide, where that is what comes next ([`Due::press`]).
    pub press: Option<(Press, Instant)>,
    /// [`Due::passed_over`].
    pub passed_over: Vec<Press>,
    /// Why something was passed over ([`Due::gone`]).
    pub gone: Option<Standing>,
    /// Whether what waits goes on waiting for an answer ([`Due::not_yet`]): the window takes all of it
    /// back and asks again.
    pub not_yet: bool,
    /// The document whose tab the window brings to its front before it carries the command out.
    pub front: Option<DocumentId>,
}

impl Order {
    /// Whether a drain holds a command that waited and is not carried out yet.
    #[must_use]
    pub fn holds_some(&self) -> bool {
        self.in_hand > 0 || !self.after_the_print.is_empty()
    }

    /// A drain gives back `count` of the commands it holds: they wait in the window's queue again.
    pub fn let_go(&mut self, count: usize) {
        self.in_hand = self.in_hand.saturating_sub(count);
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
        viewer: &Seat,
        mut behind: Option<&mut VecDeque<Behind>>,
        window: Window,
    ) -> Turn {
        let held = due.len();
        due.append(arrived);
        let (mut gone, mut press, mut passed_over) = (None, None, Vec::new());
        if window.printing {
            // A job may stand for minutes, and a press is not done so long after it was made.
            for waiting in due.drain(..) {
                if let What::Press(press) = waiting.what {
                    gone = Some(Standing::Printing);
                    passed_over.push(press);
                } else {
                    self.after_the_print.push_back(waiting);
                }
            }
        } else if !self.after_the_print.is_empty() {
            let mut first = std::mem::take(&mut self.after_the_print);
            first.append(due);
            *due = first;
        }
        let (mut front, mut command, mut not_yet) = (None, None, false);
        while let Some(next) = queue.pop_front() {
            if !self.goes_nowhere(&next) {
                command = Some(next);
                break;
            }
        }
        if command.is_none() {
            let next = next_due(due, viewer, behind.as_deref_mut());
            self.button_down |= next.button_down;
            (command, press, not_yet) = (next.command, next.press, next.not_yet);
            gone = gone.or(next.gone);
            passed_over.extend(next.passed_over);
            if let Some(Command::Focus(chosen)) = &command {
                // One chosen after it has the window already, and its own turn is still to come.
                let another = due
                    .iter()
                    .chain(behind.as_deref().into_iter().flatten())
                    .any(|waiting| matches!(waiting.command(), Some(Command::Focus(_))));
                front = (!another && *chosen != window.front).then_some(*chosen);
            }
        }
        self.in_hand = self.in_hand.saturating_sub(held).saturating_add(due.len());
        // Nothing waits and the two are apart: an arrival that was to give the front back never opened.
        if command.is_none()
            && press.is_none()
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
            press,
            passed_over,
            gone,
            not_yet,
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
        && !held.alt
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
fn standing_at(
    viewer: &dyn Answering,
    at: (f32, f32),
) -> Result<Option<(usize, PageGeometry)>, NotYet> {
    Ok(shown(viewer)?.into_iter().find(|(_, placed)| {
        let (x, y) = (at.0 - placed.origin.0, at.1 - placed.origin.1);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a page's raster in device pixels, which is thousands"
        )]
        let within = x >= 0.0 && y >= 0.0 && x < placed.width as f32 && y < placed.height as f32;
        within
    }))
}

/// The pages on the screen and where each stands, in page order, asked about no other page: behind a
/// pipe each question may be a wait, and a book has a thousand pages (ADR 10459).
///
/// Table 29's arrangements show consecutive pages, the current one among them, so the question goes out
/// from there until a page is not shown. That finds every one while a read is out, because the viewer
/// places every page of the arrangement then. At other times it places those it has read, which may
/// leave a gap, and [`Query::Reports`] has an entry for exactly those.
fn shown(viewer: &dyn Answering) -> Result<Vec<(usize, PageGeometry)>, NotYet> {
    let Answer::Page { index, of, .. } = viewer.ask(Query::CurrentPage)? else {
        return Ok(Vec::new());
    };
    let placed = |page: usize| {
        Ok(match viewer.ask(Query::PageGeometry(page))? {
            Answer::Geometry(placed) => Some((page, placed)),
            _ => None,
        })
    };
    let mut found = Vec::new();
    for page in index..of {
        let Some(one) = placed(page)? else { break };
        found.push(one);
    }
    for page in (0..index).rev() {
        let Some(one) = placed(page)? else { break };
        found.push(one);
    }
    if let Answer::Reports(read) = viewer.ask(Query::Reports)? {
        for entry in &read {
            if !found.iter().any(|(page, _)| *page == entry.page) {
                found.extend(placed(entry.page)?);
            }
        }
    }
    found.sort_unstable_by_key(|(page, _)| *page);
    Ok(found)
}

#[cfg(test)]
mod tests;

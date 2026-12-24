//! The editing commands a window sent its confined worker, kept so that a worker which replaces it
//! can be sent them again (ADRs 9821 to 9825).
//!
//! # What is kept, and why the host may keep it
//!
//! A confined document's edits are a log in its worker, and the worker is a process a document can
//! end. **What is sent again is this side's own**: the commands a person's acts became here. Nothing
//! is read back from the dead worker, so nothing it said is believed, and the new worker is sent
//! commands of the kinds it is sent anyway.
//!
//! Kept are the commands that make the worker's log what it is: [`Command::Edit`],
//! [`Command::CommitField`], [`Command::CancelField`], [`Command::Undo`] and [`Command::Redo`], in
//! the order they were sent. An undo is kept as an undo rather than by removing what it took back,
//! because what one step of an undo is, is the viewer's to decide, and the redo a person can still
//! ask for is then there as well.
//!
//! **Never kept is a command that does something outside the document's log.** A save would write a
//! second file; an answer is about a question the dead viewer asked; a file supplied or fetched
//! would be imported twice, or be read again and be another file by then; a press, an activation
//! and an extraction perform the document's actions. A file the person attached or chose *is* kept,
//! as the bytes its command carried, so the path is not read again.
//!
//! # Since the file was opened, and not since the last save
//!
//! A save is written beside the document and never over it ([`crate::saving::saved`]), so the file
//! another worker opens holds none of what was saved. Sending only what came after the save would
//! show the person their document without the saved half, and the next save would write a file
//! without it. So a save drops nothing here; it is remembered as a place in the list, and the new
//! worker is told there that what it holds is on disk ([`Command::OnDisk`], ADR 9937). Its own word
//! about unsaved work is then right, for whatever changes the document afterwards.
//!
//! # What ends the keeping
//!
//! The list is worth something only whole: an undo counts back through it, and an annotation it made
//! is named by the number its place in the list gives it. So where one entry cannot be kept, none is
//! ([`Stopped`]), and that is said when it happens rather than when the worker dies.

use std::fmt::Write as _;

use pdf_model::view::{Entered, QualifiedName};
use pdf_syntax::ObjectId;
use viewer_core::{
    AttachHome, Command, Committing, DocumentId, Edit, Event, ONE_QUESTION_AT_A_TIME,
    PointerAction, Printing, Purpose, QuestionNumber, RestrictionLevel, RestrictionOverride,
    RestrictionPolicy, RestrictionScope, Selection, Viewing,
};

/// The most commands kept for one document.
///
/// Each keystroke in a field is one command, so this is a day's typing rather than a form's; it
/// bounds how long a restart spends sending them.
pub const MOST_COMMANDS: usize = 20_000;

/// The most bytes the kept commands may hold, the files attached or chosen among them.
///
/// A keystroke's command holds the field's whole text, so this is reached by long typing in one
/// long field as well as by an attachment.
pub const MOST_BYTES: usize = 64 * 1024 * 1024;

/// How many kept commands go to the worker in one exchange.
///
/// `viewer_confined::Confined::handle_all` reads no answer until every command is written, so the
/// answers of one exchange have to fit the socket's buffer; an edit is answered in tens of bytes.
const AT_ONCE: usize = 64;

/// The most bytes the commands of such an exchange may hold together, one command alone excepted.
///
/// A worker that waits to write a long answer reads nothing, so what this side still has to write
/// has to fit the socket's buffer as well; a command alone is read whole before it is answered.
const AT_ONCE_BYTES: usize = 32 * 1024;

/// How many edits a sentence names before it counts the rest.
const NAMED: usize = 8;

/// The most bytes one edit's name takes in a sentence: a field's name is the document's to choose.
const NAME_BYTES: usize = 80;

/// What a window says as its worker ends and the kept changes wait for another.
pub const RESTORING: &str =
    "the confined viewer ended; the changes you made are being made again in another";

/// What a window says once they are made again, and what is not among them.
pub const RESTORED: &str = "the changes you made were made again in the new confined viewer; what a \
                            script, a button or a timer of the document changed was not, except \
                            where one of your changes makes it again";

/// What a window says of a save the dead worker never answered.
pub const SAVE_UNANSWERED: &str = "the save you asked for was not answered before the confined viewer ended, and nothing was \
     written: save again";

/// What a window says where making a change again asked for something outside the document.
pub const WITHHELD: &str = "a link, a form, a file or a clip the document asked for while it was \
                            being put back as it was is passed over: it was asked for the first time";

/// What an import of form data the dead worker never answered is called.
const IMPORT: &str = "the form data you imported";

/// Why the edits of a document are no longer kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// [`MOST_COMMANDS`] or [`MOST_BYTES`] was passed.
    TooMuch,
    /// Form data was imported, whose fields and annotations are in the worker's log and are no
    /// command of a person's.
    Imported,
    /// A markup was made over a selection no command states: a search's occurrence.
    Selected,
}

impl Stopped {
    /// What is said as the keeping ends.
    #[must_use]
    pub const fn said(self) -> &'static str {
        match self {
            Self::TooMuch => {
                "you have made more changes than this window keeps a copy of, so they would be lost \
                 if the confined viewer ended: save, and open the saved file to go on"
            }
            Self::Imported => {
                "form data was imported, which this window keeps no copy of, so your changes would \
                 be lost if the confined viewer ended: save, and open the saved file to go on"
            }
            Self::Selected => {
                "a markup was made over a search's result, which this window cannot make again, so \
                 your changes would be lost if the confined viewer ended: save, and open the saved \
                 file to go on"
            }
        }
    }

    /// The same as the reason edits were not made again.
    const fn reason(self) -> &'static str {
        match self {
            Self::TooMuch => "there were more than this window keeps",
            Self::Imported => "form data was imported among them",
            Self::Selected => "a markup over a search's result was among them",
        }
    }
}

/// What the end of a worker did to the edits.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Death {
    /// What the window says, in order.
    pub said: Vec<String>,
    /// Whether what the document held is gone: `false` where it will be made again.
    pub lost: bool,
}

/// One kept command.
#[derive(Debug, Clone, PartialEq)]
enum Act {
    /// [`Command::Edit`].
    Edit(Edit),
    /// [`Command::CommitField`].
    Commit(QualifiedName, Committing),
    /// [`Command::CancelField`].
    Cancel(QualifiedName),
    /// [`Command::Undo`].
    Undo,
    /// [`Command::Redo`].
    Redo,
    /// The keyboard may have left the field typed into, which commits it in the worker with no
    /// command of its own. Never stored: [`KeptEdits::left`] turns it into a commit where it did.
    Left,
    /// A save or a print, which commits every field typed into before anything else. Never stored
    /// either.
    CommitsAll,
}

/// Where the reader was looking: what a point of the viewport means.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    /// The viewport's width, height and scale.
    extent: (u32, u32, f32),
    /// The view over it.
    view: Viewing,
}

/// The selection a markup would be over, as far as commands state it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Chosen {
    /// None that is known of.
    #[default]
    Nothing,
    /// [`Selection::All`].
    All,
    /// A drag from the first point to the second.
    Swept((f32, f32), (f32, f32)),
    /// One no command states.
    Unstated,
}

/// A kept command, with what it was measured against.
#[derive(Debug, Clone, PartialEq)]
struct Kept {
    /// The command.
    act: Act,
    /// The view its points or its selection are in, where it has any.
    seen: Option<Seen>,
    /// The selection a markup is over.
    chosen: Chosen,
}

impl Kept {
    /// A command measured against nothing.
    const fn plain(act: Act) -> Self {
        Self {
            act,
            seen: None,
            chosen: Chosen::Nothing,
        }
    }

    /// The field it is about.
    const fn field(&self) -> Option<&QualifiedName> {
        match &self.act {
            Act::Edit(Edit::SetField { field, .. } | Edit::ChooseFile { field, .. })
            | Act::Commit(field, _)
            | Act::Cancel(field) => Some(field),
            Act::Edit(_) | Act::Undo | Act::Redo | Act::Left | Act::CommitsAll => None,
        }
    }

    /// The bytes it holds, near enough to bound them.
    fn weight(&self) -> usize {
        let text = match &self.act {
            Act::Edit(edit) => match edit {
                Edit::SetField { field, value } => field.len().saturating_add(match value {
                    Entered::Text(text) => text.len(),
                    Entered::Chosen(rows) => rows.len().saturating_mul(size_of::<usize>()),
                    Entered::Cleared | Entered::Selected(_) => 0,
                }),
                Edit::ChooseFile {
                    field,
                    pathname,
                    bytes,
                    ..
                } => field
                    .len()
                    .saturating_add(pathname.len())
                    .saturating_add(bytes.len()),
                Edit::Attach {
                    bytes,
                    name,
                    description,
                    ..
                } => bytes
                    .len()
                    .saturating_add(name.len())
                    .saturating_add(description.as_ref().map_or(0, String::len)),
                Edit::Detach { name } => name.len(),
                Edit::SetFreeText { text, .. }
                | Edit::SetNoteText { text, .. }
                | Edit::Note { text, .. }
                | Edit::Reply { text, .. } => text.len(),
                Edit::Markup { .. }
                | Edit::FreeText { .. }
                | Edit::State { .. }
                | Edit::Delete { .. }
                | Edit::Move { .. }
                | Edit::Resize { .. } => 0,
            },
            Act::Commit(field, _) | Act::Cancel(field) => field.len(),
            Act::Undo | Act::Redo | Act::Left | Act::CommitsAll => 0,
        };
        text.saturating_add(size_of::<Self>())
    }

    /// What a person calls it, where it is an edit.
    fn name(&self) -> Option<String> {
        let Act::Edit(edit) = &self.act else {
            return None;
        };
        let name = match edit {
            Edit::SetField { field, .. } => format!("what you entered in the field {field}"),
            Edit::ChooseFile { field, .. } => format!("the file you chose for the field {field}"),
            Edit::Markup { .. } => "a markup of selected text".to_owned(),
            Edit::FreeText { .. } => "a text box".to_owned(),
            Edit::SetFreeText { .. } => "the text of a text box".to_owned(),
            Edit::SetNoteText { .. } => "the text of a note".to_owned(),
            Edit::Attach { name, .. } => format!("the attached file {name}"),
            Edit::Detach { name } => format!("the removal of the attached file {name}"),
            Edit::Note { .. } => "a note".to_owned(),
            Edit::Reply { .. } => "a reply".to_owned(),
            Edit::State { .. } => "a review state".to_owned(),
            Edit::Delete { .. } => "the removal of an annotation".to_owned(),
            Edit::Move { .. } => "the move of an annotation".to_owned(),
            Edit::Resize { .. } => "the new size of an annotation".to_owned(),
        };
        Some(crate::untrusted::said(&name, NAME_BYTES))
    }

    /// The commands that do it again, in `commands`.
    ///
    /// The view first where a point or a selection is measured in it. A markup's selection is made
    /// by what made it: everything on the page, or the drag, whose release waits for the markup.
    fn done_again(&self, commands: &mut Vec<Command>) {
        if let Some(seen) = self.seen {
            commands.extend(seen.shown());
        }
        let pointer = |at, action| Command::Pointer { at, action };
        match self.chosen {
            Chosen::All => commands.push(Command::Select(Selection::All)),
            Chosen::Swept(from, to) => commands.extend([
                pointer(from, PointerAction::Pressed),
                pointer(to, PointerAction::Dragged),
            ]),
            Chosen::Nothing | Chosen::Unstated => {}
        }
        match &self.act {
            Act::Edit(edit) => commands.push(Command::Edit(edit.clone())),
            Act::Commit(field, by) => commands.push(Command::CommitField {
                field: field.clone(),
                by: *by,
            }),
            Act::Cancel(field) => commands.push(Command::CancelField {
                field: field.clone(),
            }),
            Act::Undo => commands.push(Command::Undo),
            Act::Redo => commands.push(Command::Redo),
            Act::Left | Act::CommitsAll => {}
        }
        match self.chosen {
            Chosen::All => commands.push(Command::Select(Selection::None)),
            Chosen::Swept(_, to) => commands.extend([
                pointer(to, PointerAction::Released),
                Command::Select(Selection::None),
            ]),
            Chosen::Nothing | Chosen::Unstated => {}
        }
    }
}

impl Seen {
    /// The commands that put the reader back here.
    fn shown(self) -> [Command; 2] {
        let (width, height, scale) = self.extent;
        [
            Command::Resize {
                width,
                height,
                scale,
            },
            Command::View(self.view),
        ]
    }
}

/// Edits named in a sentence: the first few, each once, and how many more there were.
#[derive(Debug, Default)]
struct Names {
    /// The names said.
    said: Vec<String>,
    /// The edits past them.
    more: usize,
}

impl Names {
    /// Adds `kept`, where it is an edit.
    fn add(&mut self, kept: &Kept) {
        if let Some(name) = kept.name() {
            self.name(name);
        }
    }

    /// Adds one name.
    fn name(&mut self, name: String) {
        if self.said.contains(&name) {
            return;
        }
        if self.said.len() < NAMED {
            self.said.push(name);
        } else {
            self.more = self.more.saturating_add(1);
        }
    }

    /// The names as a list, where there are any.
    fn list(&self) -> Option<String> {
        if self.said.is_empty() {
            return None;
        }
        let mut list = self.said.join(", ");
        if self.more > 0 {
            // Writing to a `String` cannot fail.
            let _ = write!(list, ", and {} more", self.more);
        }
        Some(list)
    }
}

/// Where the list stands towards the worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Phase {
    /// The worker holds what the list says.
    #[default]
    Together,
    /// The worker has gone and its replacement has not opened the file.
    Reopening,
    /// The replacement is being sent the list, of which it has been sent this many entries.
    Sending(usize),
    /// It has been sent the list, and last the exchange the dead worker did not answer.
    SendingTheLast,
}

/// What the exchange out with the worker carries.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "which kinds of command are in the exchange, any of them beside any other"
)]
struct Out {
    /// The commands that may be kept, in order, whose outcome its answer tells.
    acts: Vec<Kept>,
    /// The person's *yes* to the question about [`KeptEdits::asked`].
    granted: bool,
    /// How many of `acts` were before the command a save answers.
    save_at: Option<usize>,
    /// Whether a save itself is among the commands.
    saves: bool,
    /// Whether form data is, which ends the keeping once the worker has answered for it.
    imports: bool,
    /// Whether [`Command::Reopened`] is, so that what the document asks for was asked for before.
    reopens: bool,
}

/// Which document an `Event::Opened` puts in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The one in the window's file, which each worker opens.
    ItsOwn,
    /// One the worker found embedded in the document it showed, or the one that is embedded in.
    Embedded,
    /// One from a file supplied, which is the window's file from here on.
    Another,
}

impl Shown {
    /// What opened, where the worker had a document open before or `replaces` none, and where the
    /// file was `supplied` by the window or not.
    #[must_use]
    pub const fn of(replaces: bool, supplied: bool) -> Self {
        match (replaces, supplied) {
            (_, true) => Self::Another,
            (true, false) => Self::Embedded,
            (false, false) => Self::ItsOwn,
        }
    }
}

/// The editing commands sent for the document in one window or tab.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "facts about the worker and the window that move separately, none a state of another"
)]
pub struct KeptEdits {
    /// The commands the worker carried out, in order.
    entries: Vec<Kept>,
    /// What they weigh.
    bytes: usize,
    /// Why nothing is kept, where nothing is.
    stopped: Option<Stopped>,
    /// Whether that was said.
    stop_said: bool,
    /// The edits not kept, named: those there were when the keeping stopped, and those since.
    dropped: Names,
    /// Edits whose outcome this side could not tell, which are not sent again.
    untold: Names,
    /// The exchange out.
    out: Out,
    /// The exchange a dead worker never answered.
    unanswered: Vec<Kept>,
    /// The edit the worker holds behind a restriction's question, and the question.
    asked: Option<(QuestionNumber, Kept)>,
    /// The fields typed into since each was last committed, each with the widget that had the
    /// worker's focus then.
    typed: Vec<(QualifiedName, Option<ObjectId>)>,
    /// The widget that has the worker's focus, as last answered.
    focus: Option<ObjectId>,
    /// Where the restoration stands.
    phase: Phase,
    /// The viewport last told.
    extent: Option<(u32, u32, f32)>,
    /// The view last answered.
    view: Option<Viewing>,
    /// The selection, and the page and viewport it was made on.
    chosen: (Chosen, Option<Seen>),
    /// Where the pointer went down.
    pressed: Option<(f32, f32)>,
    /// How many entries the last save that reached the disk wrote.
    written: Option<usize>,
    /// Where a save answered by the exchange just taken in stands in the list.
    save_point: usize,
    /// Whether the worker says its document holds unsaved work.
    worker_dirty: bool,
    /// Whether the worker has just been given again what its predecessor had, so that its word about
    /// unsaved work is due and was not passed on while it was given.
    restored: bool,
    /// Whether the events now read answer what was done before.
    replayed: bool,
    /// Why the list was given up as the last worker ended, until what waits in the window has been
    /// given up with it.
    given_up: Option<&'static str>,
    /// Whether a document opened in the exchange whose events are being read.
    opening: bool,
    /// Whether the document is one embedded in the window's file, which a new worker does not open.
    embedded: bool,
    /// The person's answer to whether the document's scripts run.
    scripts: Option<bool>,
    /// What goes to the worker ahead of the list, an exchange each.
    first: Vec<Command>,
}

/// Whether `command` may take the keyboard from the field it is in, so that the exchange that
/// carries it asks [`viewer_core::Query::Focus`] for [`KeptEdits::answered`].
#[must_use]
pub fn may_leave_a_field(command: &Command) -> bool {
    matches!(
        command.bare(),
        Command::Focused(_)
            | Command::Pointer {
                action: PointerAction::Pressed,
                ..
            }
    )
}

/// How many of `held`'s leading commands may go to the worker in one exchange, so that what its
/// answers say of an edit can be told from what they say of the rest.
///
/// A refusal and a question name an operation and not a command, so an edit shares its exchange
/// with nothing but more typing in the same field, which is refused or asked about as one. And the
/// focus is answered for the end of an exchange, so what may move it is the last of its own. The
/// view is answered there as well, so what begins a selection waits for the answer to anything but
/// the pointer ahead of it: a selection is kept with the view it was made in.
#[must_use]
pub fn together(held: &[Command]) -> usize {
    if let Some(Command::Edit(edit)) = held.first() {
        let Edit::SetField { field, .. } = edit else {
            return 1;
        };
        return held
            .iter()
            .take_while(|command| {
                matches!(command, Command::Edit(Edit::SetField { field: next, .. })
                    if next == field)
            })
            .count();
    }
    let edit = held
        .iter()
        .position(|command| matches!(command, Command::Edit(_)));
    let left = held
        .iter()
        .position(may_leave_a_field)
        .map(|at| at.saturating_add(1));
    let selects = held
        .iter()
        .position(|command| {
            matches!(
                command,
                Command::Select(Selection::All)
                    | Command::Pointer {
                        action: PointerAction::Pressed,
                        ..
                    }
            )
        })
        .filter(|at| {
            held.iter()
                .take(*at)
                .any(|ahead| !matches!(ahead, Command::Pointer { .. }))
        });
    [edit, left, selects]
        .into_iter()
        .flatten()
        .fold(held.len(), usize::min)
}

impl KeptEdits {
    /// `commands` go to the worker in one exchange. Not asked about [`Self::next_exchange`]'s.
    pub fn sending(&mut self, commands: &[Command]) {
        for command in commands {
            self.send_one(command);
        }
    }

    /// [`Self::sending`] for one command.
    fn send_one(&mut self, command: &Command) {
        if let Command::InAnswerTo { question, answer } = command
            && let Command::Answer { proceed, .. } = answer.as_ref()
        {
            if self
                .asked
                .as_ref()
                .is_some_and(|(asked, _)| asked == question)
            {
                if *proceed {
                    self.out.granted = true;
                } else {
                    self.asked = None;
                }
            }
            // The question may have been about a save.
            self.out.save_at.get_or_insert(self.out.acts.len());
            return;
        }
        match command.bare() {
            Command::Edit(edit) => self.send_edit(edit),
            Command::CommitField { field, by } => {
                self.out
                    .acts
                    .push(Kept::plain(Act::Commit(field.clone(), *by)));
            }
            Command::CancelField { field } => {
                self.out.acts.push(Kept::plain(Act::Cancel(field.clone())));
            }
            Command::Undo => self.out.acts.push(Kept::plain(Act::Undo)),
            Command::Redo => self.out.acts.push(Kept::plain(Act::Redo)),
            Command::Save | Command::SaveFreshCopy { .. } => {
                self.out.acts.push(Kept::plain(Act::CommitsAll));
                self.out.saves = true;
                self.out.save_at.get_or_insert(self.out.acts.len());
            }
            // What is printed is the committed value, as what is saved is.
            Command::Print(Printing::Start(_)) => {
                self.out.acts.push(Kept::plain(Act::CommitsAll));
            }
            Command::Focused(_) => self.out.acts.push(Kept::plain(Act::Left)),
            Command::Resize {
                width,
                height,
                scale,
            } => self.extent = Some((*width, *height, *scale)),
            Command::Select(Selection::All) => self.chosen = (Chosen::All, self.seen()),
            Command::Select(Selection::None) => self.chosen = (Chosen::Nothing, None),
            // A fragment may have a word selected as the document opens (Annex O's `search`).
            Command::Find(_)
            | Command::Open {
                fragment: Some(_), ..
            } => {
                self.chosen = (Chosen::Unstated, None);
            }
            Command::Pointer { at, action } => self.send_pointer(*at, *action),
            Command::Reopened { .. } => self.out.reopens = true,
            command if imports(command) => self.out.imports = true,
            _ => {}
        }
    }

    /// An edit goes out, with the view and the selection it is measured against.
    fn send_edit(&mut self, edit: &Edit) {
        let mut kept = Kept::plain(Act::Edit(edit.clone()));
        match edit {
            Edit::Markup { .. } => {
                let (chosen, made_on) = self.chosen;
                let page = |seen: Option<Seen>| seen.map(|seen| seen.view.page);
                match chosen {
                    // The worker marks nothing where nothing is selected.
                    Chosen::Nothing => return,
                    // A page turned since may have ended the selection, which this side is not
                    // told, so a markup after one is no more stated than a search's.
                    Chosen::All | Chosen::Swept(..) if page(made_on) == page(self.seen()) => {
                        kept.seen = made_on;
                        kept.chosen = chosen;
                    }
                    Chosen::All | Chosen::Swept(..) | Chosen::Unstated => {
                        kept.chosen = Chosen::Unstated;
                    }
                }
            }
            Edit::FreeText { .. }
            | Edit::Note { .. }
            | Edit::Move { .. }
            | Edit::Resize { .. }
            | Edit::Attach {
                home: AttachHome::Page { .. },
                ..
            } => kept.seen = self.seen(),
            _ => {}
        }
        self.out.acts.push(kept);
    }

    /// The pointer goes out: a press may take the keyboard from a field, and a drag selects.
    fn send_pointer(&mut self, at: (f32, f32), action: PointerAction) {
        match action {
            PointerAction::Pressed => {
                self.pressed = Some(at);
                self.chosen = (Chosen::Nothing, self.seen());
                self.out.acts.push(Kept::plain(Act::Left));
            }
            // A move with the button down is a drag in the viewer as well.
            PointerAction::Moved | PointerAction::Dragged => {
                if let Some(from) = self.pressed
                    && action == PointerAction::Dragged
                    && from != at
                {
                    let made_on = self.chosen.1;
                    self.chosen = if made_on == self.seen() {
                        (Chosen::Swept(from, at), made_on)
                    } else {
                        (Chosen::Unstated, None)
                    };
                }
            }
            PointerAction::Released => self.pressed = None,
        }
    }

    /// The viewport and the view as they are now, where both are known.
    fn seen(&self) -> Option<Seen> {
        Some(Seen {
            extent: self.extent?,
            view: self.view?,
        })
    }

    /// The worker answered an exchange with a page shown at `view`.
    pub fn looked(&mut self, view: Viewing) {
        // Sending the list moves the view about, and where the reader is does not change by it.
        if self.phase == Phase::Together {
            self.view = Some(view);
        }
    }

    /// The exchange out is answered with `events`, none of which has been acted on yet, and the
    /// worker's focus is on `focus` after it, where that was asked ([`may_leave_a_field`]) and is on
    /// a widget the view shows. Answers what the window says.
    pub fn answered(&mut self, events: &[Event], focus: Option<ObjectId>) -> Option<String> {
        self.replayed = self.out.reopens;
        self.opening = false;
        match self.phase {
            Phase::Sending(sent) => {
                self.replayed = true;
                if sent < self.entries.len()
                    || !self.unanswered.is_empty()
                    || !self.first.is_empty()
                {
                    return None;
                }
                Some(self.finished())
            }
            Phase::SendingTheLast => {
                self.settle(events, focus);
                Some(self.finished())
            }
            Phase::Together | Phase::Reopening => {
                self.settle(events, focus);
                let stopped = self.stopped.filter(|_| !self.stop_said)?;
                self.stop_said = true;
                Some(stopped.said().to_owned())
            }
        }
    }

    /// The list is with the new worker: what is said of it.
    fn finished(&mut self) -> String {
        self.phase = Phase::Together;
        self.restored = true;
        match std::mem::take(&mut self.untold).list() {
            Some(names) => format!("{RESTORED}. Not made again: {names}"),
            None => RESTORED.to_owned(),
        }
    }

    /// Takes in what became of the exchange out: what the worker carried out is kept.
    fn settle(&mut self, events: &[Event], focus: Option<ObjectId>) {
        let Out {
            acts,
            granted,
            save_at,
            imports,
            ..
        } = std::mem::take(&mut self.out);
        let asking = events.iter().find_map(|event| match event {
            // §12.11.6's question is about a file that is not open, on which no edit waits.
            Event::Asking {
                operation, number, ..
            } if *operation != pdf_model::restriction::Operation::Process => Some(*number),
            _ => None,
        });
        let refused = events
            .iter()
            .any(|event| matches!(event, Event::Refused { .. }));
        // An edit that would ask while another question waits is not done, and is said in a report.
        let passed_over = events.iter().any(|event| {
            matches!(event, Event::Reported { notes, .. }
                if notes.iter().any(|note| note.contains(ONE_QUESTION_AT_A_TIME)))
        });
        let saved = events
            .iter()
            .any(|event| matches!(event, Event::Saved { .. } | Event::FreshCopy { .. }));
        if granted && let Some((_, kept)) = self.asked.take() {
            self.push(kept);
        }
        let mut held = false;
        let sent = acts.len();
        for (index, kept) in acts.into_iter().enumerate() {
            if save_at == Some(index) {
                self.saved_here(saved);
            }
            if kept.act == Act::Left {
                self.left(focus);
            } else if !matches!(kept.act, Act::Edit(_)) {
                self.push(kept);
            } else if let Some(number) = asking {
                // The first is held behind the question; more typing behind it was not done.
                if !held {
                    self.asked = Some((number, kept));
                    held = true;
                }
            } else if passed_over {
                self.untold.add(&kept);
            } else if !refused {
                self.push(kept);
            }
        }
        if save_at == Some(sent) {
            self.saved_here(saved);
        }
        // Asked of a widget the view does not show, the worker answers none, and it is there still.
        if focus.is_some() {
            self.focus = focus;
        }
        if imports {
            self.stop(Stopped::Imported);
        }
    }

    /// The keyboard may have left the field it was in: the worker commits what was typed there as
    /// its focus leaves the widget, and at no other press.
    ///
    /// After an act that can move it, a focus the worker answers none for is on nothing: a press on
    /// a widget is on one the view shows.
    fn left(&mut self, focus: Option<ObjectId>) {
        let before = std::mem::replace(&mut self.focus, focus);
        if before.is_some() && before != focus {
            self.commit_the_typed(|typed_at| typed_at == before);
        }
    }

    /// The place in the list of a save.
    fn saved_here(&mut self, saved: bool) {
        if saved {
            self.save_point = self.entries.len();
        }
    }

    /// Keeps a command the worker carried out.
    fn push(&mut self, kept: Kept) {
        if kept.act == Act::CommitsAll {
            self.commit_the_typed(|_| true);
            return;
        }
        if self.stopped.is_some() {
            self.dropped.add(&kept);
            return;
        }
        if kept.chosen == Chosen::Unstated {
            self.stop(Stopped::Selected);
            self.dropped.add(&kept);
            return;
        }
        if let Some(field) = kept.field() {
            let known = self.typed.iter().position(|(typed, _)| typed == field);
            match (known, matches!(kept.act, Act::Edit(_))) {
                // In the place it has: the worker commits them in the order they were typed into.
                (Some(at), true) => {
                    if let Some((_, typed_at)) = self.typed.get_mut(at) {
                        *typed_at = self.focus;
                    }
                }
                (None, true) => self.typed.push((field.clone(), self.focus)),
                (Some(at), false) => {
                    self.typed.remove(at);
                }
                (None, false) => {}
            }
        }
        self.store(kept);
    }

    /// Keeps a commit of each field typed into while the focus was where `ends` answers for.
    fn commit_the_typed(&mut self, ends: impl Fn(Option<ObjectId>) -> bool) {
        let (ended, going_on) = std::mem::take(&mut self.typed)
            .into_iter()
            .partition(|(_, typed_at)| ends(*typed_at));
        self.typed = going_on;
        let ended: Vec<(QualifiedName, Option<ObjectId>)> = ended;
        for (field, _) in ended {
            self.store(Kept::plain(Act::Commit(field, Committing::Unstated)));
        }
    }

    /// Stores one entry, or stops keeping where it passes a bound.
    fn store(&mut self, kept: Kept) {
        if self.stopped.is_some() {
            self.dropped.add(&kept);
            return;
        }
        let bytes = self.bytes.saturating_add(kept.weight());
        if self.entries.len() >= MOST_COMMANDS || bytes > MOST_BYTES {
            self.stop(Stopped::TooMuch);
            self.dropped.add(&kept);
            return;
        }
        self.bytes = bytes;
        self.entries.push(kept);
    }

    /// Lets the list go, keeping the names of what was in it.
    fn stop(&mut self, why: Stopped) {
        if self.stopped.is_some() {
            return;
        }
        self.stopped = Some(why);
        for kept in std::mem::take(&mut self.entries) {
            self.dropped.add(&kept);
        }
        self.bytes = 0;
        self.typed.clear();
        self.written = None;
    }

    /// The bytes a save answered with are on the disk.
    pub fn saved(&mut self) {
        if self.stopped.is_none() {
            self.written = Some(self.save_point);
        }
    }

    /// `Event::Dirty`: what the unsaved mark shows for it, or `None` where it answers the list,
    /// during which the mark stays as it was and after which [`Self::moved_mark`] states it.
    pub fn told(&mut self, dirty: bool) -> Option<bool> {
        self.worker_dirty = dirty;
        if self.is_restoring() || self.replayed {
            return None;
        }
        Some(self.mark())
    }

    /// Whether the document holds an edit no save has written: the worker's word, which was told of
    /// the last save in its place among the edits it was sent ([`Command::OnDisk`]).
    #[must_use]
    pub const fn mark(&self) -> bool {
        self.worker_dirty
    }

    /// The mark, once, behind what a new worker was given again: what it said of unsaved work
    /// meanwhile was about a document on its way to what it was, and was not passed on.
    ///
    /// Where the list was given up nothing was given again, and a mark that is off says nothing: the
    /// window goes on saying what was lost.
    #[must_use]
    pub fn moved_mark(&mut self) -> Option<bool> {
        let given_again = std::mem::take(&mut self.restored);
        let opened_again = std::mem::take(&mut self.replayed) && self.worker_dirty;
        (self.phase == Phase::Together && (given_again || opened_again)).then(|| self.mark())
    }

    /// The worker is gone and another will be started for the same document.
    pub fn worker_died(&mut self) -> Death {
        let mut death = Death::default();
        let out = std::mem::take(&mut self.out);
        if out.saves {
            death.said.push(SAVE_UNANSWERED.to_owned());
        }
        if self.phase == Phase::Reopening {
            // The new worker never had the document, so the list was not sent and is still owed.
            return death;
        }
        // Its questions went with it, and what waited on one was never done.
        if let Some((_, kept)) = self.asked.take() {
            if out.granted {
                // The person said yes to it, so it is theirs, and is not asked about again.
                self.push(kept);
            } else {
                self.untold.add(&kept);
            }
        }
        if out.imports {
            self.untold.name(IMPORT.to_owned());
        }
        self.unanswered.extend(
            out.acts
                .into_iter()
                .filter(|kept| !matches!(kept.act, Act::Left | Act::CommitsAll)),
        );
        // The new worker says its own of the list; until it does, nothing is known of it.
        self.worker_dirty = false;
        self.first.clear();
        self.pressed = None;
        self.focus = None;
        self.chosen = (Chosen::Nothing, None);
        let again = matches!(self.phase, Phase::Sending(_) | Phase::SendingTheLast);
        if again || self.stopped.is_some() {
            let why = match self.stopped {
                Some(stopped) => stopped.reason(),
                None => {
                    "the confined viewer ended a second time while making them again, and it is \
                         not tried a third time"
                }
            };
            death.said.extend(self.give_up(why));
            self.given_up = Some(why);
            death.lost = true;
            return death;
        }
        if self.entries.is_empty() && self.unanswered.is_empty() {
            let why = "the confined viewer ended before it made them";
            let named = self.give_up(why);
            self.given_up = named.is_some().then_some(why);
            death.said.extend(named);
            death.lost = true;
            return death;
        }
        self.phase = Phase::Reopening;
        death.said.push(RESTORING.to_owned());
        death
    }

    /// Forgets every edit, answering the sentence that names them, where there were any.
    fn give_up(&mut self, why: &str) -> Option<String> {
        let mut names = std::mem::take(&mut self.dropped);
        for kept in self.entries.iter().chain(&self.unanswered) {
            names.add(kept);
        }
        let untold = std::mem::take(&mut self.untold);
        names.more = names.more.saturating_add(untold.more);
        for name in untold.said {
            names.name(name);
        }
        *self = Self {
            extent: self.extent,
            view: self.view,
            scripts: self.scripts,
            ..Self::default()
        };
        names
            .list()
            .map(|names| format!("these changes were not made again, because {why}: {names}"))
    }

    /// The window takes no more commands: what is said of edits that waited to be made again.
    pub fn abandoned(&mut self) -> Option<String> {
        if self.phase == Phase::Together {
            return None;
        }
        self.give_up("this window has stopped")
    }

    /// The new worker is handed the file, which is `same` as the last was handed or has changed
    /// since. Answers what is said where the edits are not made in a file they were not made in.
    ///
    /// `waiting` takes out of the window's own queue the changes a person made while the last
    /// worker was busy ([`is_a_change`]). It is called where the list was given up, and its changes
    /// go the same way: each was made to a document that held what is lost, and where the file has
    /// changed, the annotation or the point it names is another's (ADR 9938).
    pub fn handed_again(
        &mut self,
        same: bool,
        waiting: impl FnOnce() -> Vec<Command>,
    ) -> Option<String> {
        let given_up = self.given_up.take();
        let why = if self.embedded {
            self.scripts = None;
            "they were made in a document embedded in this file, and the file is what is open again"
        } else if same {
            given_up?
        } else {
            // Whether its scripts may run was answered about the file as it was.
            self.scripts = None;
            "the file on the disk has changed since you made them"
        };
        for command in waiting() {
            if let Command::Edit(edit) = command {
                self.untold.add(&Kept::plain(Act::Edit(edit)));
            }
        }
        self.give_up(why)
    }

    /// What a worker that replaces another is told of `document` as it opens it again, ahead of the
    /// edits: that it was `presented` before, so that its opening scripts run where they first ran,
    /// and the person's answer about its scripts, so that they judge the first edit as they did.
    /// `None` where neither is so.
    #[must_use]
    pub fn reopened(&self, document: DocumentId, presented: bool) -> Option<Command> {
        (presented || self.scripts.is_some()).then_some(Command::Reopened {
            document,
            presented,
            scripts: self.scripts,
        })
    }

    /// `Event::Opened`: what stands in the window now, which is `shown`. The window's own document in a
    /// new worker is sent the list next; of any other nothing is kept yet.
    ///
    /// The document a collection presents first (ISO 32000-2 §12.3.5.1) opens beside its container
    /// and at every opening of the file, so it is the window's own.
    pub fn opened(&mut self, shown: Shown) {
        let beside_another = std::mem::replace(&mut self.opening, true);
        match shown {
            Shown::ItsOwn => {
                if self.phase == Phase::Reopening {
                    self.phase = Phase::Sending(0);
                }
            }
            Shown::Embedded if beside_another => {}
            Shown::Embedded | Shown::Another => {
                *self = Self {
                    extent: self.extent,
                    opening: true,
                    embedded: shown == Shown::Embedded,
                    ..Self::default()
                };
            }
        }
    }

    /// Whether the list is being sent, so that what a person does waits behind it.
    #[must_use]
    pub const fn is_restoring(&self) -> bool {
        matches!(self.phase, Phase::Sending(_) | Phase::SendingTheLast)
    }

    /// The next exchange that sends the list, the worker being free; `None` where none is owed.
    ///
    /// **Every kept edit was let through by the reader's levels when it was made**, so the list is
    /// sent with the levels off and nothing in it is asked or refused a second time. `levels`, the
    /// reader's own, and `departures`, where this document's differ from them, are told again behind
    /// it, and ahead of the exchange the dead worker did not answer, whose edit nobody has judged.
    pub fn next_exchange(
        &mut self,
        document: DocumentId,
        levels: RestrictionPolicy,
        departures: RestrictionOverride,
    ) -> Option<Vec<Command>> {
        let Phase::Sending(sent) = self.phase else {
            return None;
        };
        // Alone, so that every event answering it is about it and about the file it may carry.
        if !self.first.is_empty() {
            return Some(vec![self.first.remove(0)]);
        }
        let mut commands = Vec::new();
        let restrict = |levels, departures| {
            [
                Command::Restrict(RestrictionScope::Window(levels)),
                Command::Restrict(RestrictionScope::Document(departures)),
            ]
        };
        let left = self.entries.get(sent..).unwrap_or_default();
        let on_disk = || Command::OnDisk { document };
        if left.is_empty() {
            if self.entries.is_empty() && self.written.is_some() {
                commands.push(on_disk());
            }
            self.phase = Phase::SendingTheLast;
            for kept in std::mem::take(&mut self.unanswered) {
                kept.done_again(&mut commands);
                self.out.acts.push(kept);
            }
            commands.extend(self.seen().into_iter().flat_map(Seen::shown));
            return Some(commands);
        }
        if sent == 0 {
            commands.extend(restrict(
                RestrictionPolicy::uniform(RestrictionLevel::Off),
                RestrictionOverride::NONE,
            ));
        }
        let mut bytes = 0_usize;
        let now = left
            .iter()
            .take(AT_ONCE)
            .take_while(|kept| {
                bytes = bytes.saturating_add(kept.weight());
                bytes <= AT_ONCE_BYTES
            })
            .count()
            .max(1);
        for (at, kept) in (sent..).zip(left.iter().take(now)) {
            if self.written == Some(at) {
                commands.push(on_disk());
            }
            kept.done_again(&mut commands);
        }
        if now == left.len() {
            if self.written == Some(self.entries.len()) {
                commands.push(on_disk());
            }
            commands.extend(self.seen().into_iter().flat_map(Seen::shown));
            commands.extend(restrict(levels, departures));
        }
        self.phase = Phase::Sending(sent.saturating_add(now));
        Some(commands)
    }

    /// `command`, unless it answers something the worker asked while the list is being sent: that
    /// goes ahead of what is left of the list, since what the worker does next may wait on it.
    ///
    /// Form data is no such answer: it changes the document, so it waits as an edit does. And
    /// [`Self::reopened`]'s command goes there too, whose place is ahead of the first edit.
    pub fn goes_first(&mut self, command: Command) -> Option<Command> {
        if matches!(command, Command::Reopened { .. }) && self.phase == Phase::Reopening {
            self.first.push(command);
            return None;
        }
        if matches!(self.phase, Phase::Sending(_))
            && !imports(&command)
            && matches!(
                command.bare(),
                Command::Answer { .. }
                    | Command::AnswerScripts { .. }
                    | Command::AnswerScript { .. }
                    | Command::Supply { .. }
                    | Command::SupplyFor { .. }
            )
        {
            self.first.push(command);
            return None;
        }
        Some(command)
    }

    /// Whether `event` is the document asking, on account of what is done again, for something
    /// outside itself: it was asked for and served when that was first done, at the reader's level
    /// for it (ADR 9940).
    #[must_use]
    pub const fn withholds(&self, event: &Event) -> bool {
        self.replayed
            && matches!(
                event,
                Event::OpenUri { .. }
                    | Event::Submit { .. }
                    | Event::NeedsFile { .. }
                    | Event::Media { .. }
                    | Event::OperateMedia { .. }
                    | Event::Extracted { .. }
            )
    }

    /// The person answered whether the document's scripts run.
    pub fn scripts_answered(&mut self, proceed: bool) {
        self.scripts = Some(proceed);
    }

    /// That answer again, for the same file in a new worker that asks although it was told
    /// ([`Self::reopened`]). `None` where the person has not answered for this file.
    #[must_use]
    pub fn scripts_answered_again(&self, document: DocumentId) -> Option<Command> {
        self.scripts
            .map(|proceed| Command::AnswerScripts { document, proceed })
    }
}

/// Whether `command` changes the document as a person's own act, so that what it was done to has to
/// be there when it is carried out.
#[must_use]
pub fn is_a_change(command: &Command) -> bool {
    matches!(
        command.bare(),
        Command::Edit(_)
            | Command::Undo
            | Command::Redo
            | Command::CommitField { .. }
            | Command::CancelField { .. }
    )
}

/// Whether `command` brings form data into the document (§12.7.6.4, §12.7.8).
fn imports(command: &Command) -> bool {
    match command.bare() {
        Command::Supply { purpose, bytes } | Command::SupplyFor { purpose, bytes, .. } => {
            *purpose == Purpose::ImportData && bytes.is_some()
        }
        Command::Respond { .. } => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use pdf_model::restriction::Operation;
    use pdf_model::view::{Entered, Markup, QualifiedName};
    use pdf_syntax::ObjectId;
    use viewer_core::{
        Command, Committing, DocumentId, Edit, Event, FocusMove, ONE_QUESTION_AT_A_TIME,
        PointerAction, Purpose, QuestionNumber, RestrictionLevel, RestrictionOverride,
        RestrictionPolicy, RestrictionScope, Selection, Viewing, Zoom,
    };

    use super::{
        KeptEdits, MOST_BYTES, RESTORED, RESTORING, SAVE_UNANSWERED, Shown, Stopped, together,
    };

    const DOCUMENT: DocumentId = DocumentId(0);

    fn filled(field: &str, text: &str) -> Command {
        Command::Edit(Edit::SetField {
            field: QualifiedName::root(field),
            value: Entered::Text(text.to_owned()),
        })
    }

    fn committed(field: &str) -> Command {
        Command::CommitField {
            field: QualifiedName::root(field),
            by: Committing::Enter,
        }
    }

    fn page(page: usize) -> Viewing {
        Viewing {
            page,
            layout: None,
            zoom: Zoom::FitPage,
            scroll: (0.0, 0.0),
        }
    }

    fn saved() -> Event {
        Event::Saved {
            document: DOCUMENT,
            bytes: Vec::new(),
        }
    }

    fn asking(number: u64) -> Event {
        Event::Asking {
            document: DOCUMENT,
            operation: Operation::FillInForm,
            notes: Vec::new(),
            number: QuestionNumber::new(number),
        }
    }

    fn answer(proceed: bool, number: u64) -> Command {
        Command::Answer {
            document: DOCUMENT,
            proceed,
        }
        .in_answer_to(QuestionNumber::new(number))
    }

    /// One exchange, sent and answered.
    fn exchange(kept: &mut KeptEdits, command: Command, events: &[Event]) -> Option<String> {
        kept.sending(&[command]);
        kept.answered(events, None)
    }

    /// The worker's death, its replacement opening the same file, and every exchange that sends the
    /// list, as text; the last sentence said beside it.
    fn sent_again(kept: &mut KeptEdits) -> (Vec<String>, Option<String>) {
        let death = kept.worker_died();
        assert!(!death.lost, "{death:?}");
        assert_eq!(kept.handed_again(true, Vec::new), None);
        kept.opened(Shown::ItsOwn);
        let (mut sent, mut said) = (Vec::new(), None);
        while kept.is_restoring() {
            let commands = kept
                .next_exchange(
                    DOCUMENT,
                    RestrictionPolicy::default(),
                    RestrictionOverride::NONE,
                )
                .expect("one is owed");
            sent.extend(
                commands
                    .iter()
                    .filter(|command| !matches!(command, Command::Restrict(_)))
                    .map(|command| format!("{command:?}")),
            );
            said = kept.answered(&[], None);
        }
        (sent, said)
    }

    fn texts(commands: &[Command]) -> Vec<String> {
        commands
            .iter()
            .map(|command| format!("{command:?}"))
            .collect()
    }

    /// **An edit, its undo and its redo are sent again as they were done**, so that the redo still
    /// there after a last undo is there in the new worker too.
    #[test]
    fn an_undo_and_a_redo_are_sent_again_in_order() {
        let mut kept = KeptEdits::default();
        for command in [
            filled("a", "1"),
            committed("a"),
            Command::Undo,
            Command::Redo,
            Command::Undo,
        ] {
            assert_eq!(exchange(&mut kept, command, &[]), None);
        }
        let (sent, said) = sent_again(&mut kept);
        assert_eq!(
            sent,
            texts(&[
                filled("a", "1"),
                committed("a"),
                Command::Undo,
                Command::Redo,
                Command::Undo,
            ])
        );
        assert_eq!(said.as_deref(), Some(RESTORED));
        assert!(
            kept.next_exchange(
                DOCUMENT,
                RestrictionPolicy::default(),
                RestrictionOverride::NONE
            )
            .is_none(),
            "sent once"
        );
    }

    /// **The levels are off while the list is sent and the reader's again behind it**, the
    /// document's own departures from them as well: what is in the list was let through once, and is
    /// neither asked about nor refused again. The edit the dead worker did not answer goes behind
    /// both.
    #[test]
    fn the_list_is_sent_with_the_levels_off_and_the_readers_put_back() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        kept.sending(&[filled("b", "2")]);
        let _ = kept.worker_died();
        kept.opened(Shown::ItsOwn);
        let levels = RestrictionPolicy::uniform(RestrictionLevel::Ask);
        let departures =
            RestrictionOverride::NONE.with(Operation::FillInForm, Some(RestrictionLevel::On));
        let mut commands = kept
            .next_exchange(DOCUMENT, levels, departures)
            .expect("the list");
        let _ = kept.answered(&[], None);
        commands.extend(
            kept.next_exchange(DOCUMENT, levels, departures)
                .expect("the last"),
        );
        let window = |levels| Command::Restrict(RestrictionScope::Window(levels));
        let document = |levels| Command::Restrict(RestrictionScope::Document(levels));
        assert_eq!(
            texts(&commands),
            texts(&[
                window(RestrictionPolicy::uniform(RestrictionLevel::Off)),
                document(RestrictionOverride::NONE),
                filled("a", "1"),
                window(levels),
                document(departures),
                filled("b", "2"),
            ])
        );
    }

    /// **An edit refused, or declined at its question, is not the document's and is not sent**; one
    /// allowed is, in the place its answer gave it.
    #[test]
    fn only_what_the_worker_carried_out_is_sent_again() {
        let mut kept = KeptEdits::default();
        let refused = Event::Refused {
            document: DOCUMENT,
            operation: Operation::FillInForm,
            notes: Vec::new(),
        };
        let _ = exchange(&mut kept, filled("refused", "1"), &[refused]);
        let _ = exchange(&mut kept, filled("declined", "1"), &[asking(1)]);
        let _ = exchange(&mut kept, answer(false, 1), &[]);
        let _ = exchange(&mut kept, filled("allowed", "1"), &[asking(2)]);
        let _ = exchange(&mut kept, Command::Undo, &[]);
        let _ = exchange(&mut kept, answer(true, 2), &[]);
        let (sent, _) = sent_again(&mut kept);
        assert_eq!(sent, texts(&[Command::Undo, filled("allowed", "1")]));
    }

    /// An edit whose question nobody had answered was never made, so it is named and not sent.
    #[test]
    fn an_edit_behind_a_question_is_named() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let _ = exchange(&mut kept, filled("waiting", "1"), &[asking(1)]);
        let (sent, said) = sent_again(&mut kept);
        assert_eq!(sent, texts(&[filled("a", "1")]));
        assert!(said.is_some_and(|said| said.contains("waiting")));
    }

    /// **The exchange the dead worker did not answer is sent last and judged by the reader's own
    /// levels**, for nobody has said yes to it.
    #[test]
    fn the_unanswered_edit_is_sent_behind_the_levels() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        kept.sending(&[filled("b", "2")]);
        let _ = kept.worker_died();
        kept.opened(Shown::ItsOwn);
        let first = kept
            .next_exchange(
                DOCUMENT,
                RestrictionPolicy::default(),
                RestrictionOverride::NONE,
            )
            .expect("the list");
        assert!(matches!(first.last(), Some(Command::Restrict(_))));
        assert_eq!(kept.answered(&[], None), None);
        let last = kept
            .next_exchange(
                DOCUMENT,
                RestrictionPolicy::default(),
                RestrictionOverride::NONE,
            )
            .expect("the last");
        assert_eq!(texts(&last), texts(&[filled("b", "2")]));
        assert_eq!(kept.answered(&[], None).as_deref(), Some(RESTORED));
        let (sent, _) = sent_again(&mut kept);
        assert_eq!(sent, texts(&[filled("a", "1"), filled("b", "2")]));
    }

    /// **A save asked for and not answered is said, and is not sent again**: it would write a file.
    #[test]
    fn an_unanswered_save_is_said_and_not_sent() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        kept.sending(&[Command::Save]);
        assert_eq!(
            kept.worker_died().said,
            [SAVE_UNANSWERED.to_owned(), RESTORING.to_owned()]
        );
    }

    /// **A save drops nothing, since the file opened again is the one before it**, and it commits
    /// what was typed, so the list does too.
    #[test]
    fn a_save_then_an_edit_are_both_sent_again() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let _ = exchange(&mut kept, Command::Save, &[saved()]);
        kept.saved();
        let _ = exchange(&mut kept, filled("b", "2"), &[]);
        let _ = kept.told(true);
        let (sent, _) = sent_again(&mut kept);
        assert_eq!(sent.len(), 4, "{sent:?}");
        assert!(sent[1].contains("CommitField"), "{sent:?}");
        assert!(sent[2].contains("OnDisk"), "{sent:?}");
        assert_eq!(kept.told(true), None, "it answers the list");
        assert_eq!(kept.moved_mark(), Some(true), "b is in no file");
    }

    /// **The new worker is told of the last save where it stood among the edits**, so that its word
    /// is the mark's from then on, off as well as on (ADR 9937). A save that did not reach the disk
    /// is told of nowhere.
    #[test]
    fn the_new_worker_is_told_where_the_last_save_was() {
        for reached in [true, false] {
            let mut kept = KeptEdits::default();
            let _ = exchange(&mut kept, filled("a", "1"), &[]);
            let _ = kept.told(true);
            let _ = exchange(&mut kept, Command::Save, &[saved()]);
            if reached {
                kept.saved();
                assert_eq!(kept.told(false), Some(false));
            }
            let (sent, _) = sent_again(&mut kept);
            let told = sent.iter().position(|command| command.contains("OnDisk"));
            assert_eq!(told, reached.then_some(sent.len() - 1), "{sent:?}");
            assert_eq!(kept.told(!reached), None, "it answers the list");
            assert_eq!(kept.moved_mark(), Some(!reached));
            assert_eq!(kept.moved_mark(), None, "and is stated once");
        }
    }

    /// **What waited in the window goes the way of the list** (ADR 9938): a change is taken out of
    /// the queue and named where the file changed or a second death gave the list up, and stays
    /// where the list is sent again.
    #[test]
    fn a_waiting_edit_is_not_sent_where_the_list_is_given_up() {
        let waiting = || vec![Command::Undo, filled("b", "2")];
        let died = || {
            let mut kept = KeptEdits::default();
            let _ = exchange(&mut kept, filled("a", "1"), &[]);
            let _ = kept.worker_died();
            kept
        };
        let mut kept = died();
        assert_eq!(kept.handed_again(true, || panic!("nothing is taken")), None);
        let said = died().handed_again(false, waiting).expect("both are named");
        assert!(
            said.contains("field a") && said.contains("field b"),
            "{said}"
        );

        kept.opened(Shown::ItsOwn);
        assert!(kept.worker_died().lost);
        let said = kept.handed_again(true, waiting).expect("it is named");
        assert!(
            said.contains("second time") && said.contains("field b"),
            "{said}"
        );
        assert!(!said.contains("field a"), "already said: {said}");

        // Nothing was kept, and still the waiting edit was made in another file.
        let mut kept = KeptEdits::default();
        let _ = kept.worker_died();
        let said = kept.handed_again(false, waiting).expect("it is named");
        assert!(
            said.contains("has changed") && said.contains("field b"),
            "{said}"
        );
    }

    /// The worker commits what was typed into a field as its focus leaves the widget, with no
    /// command, so the list states that commit, and no other: a press in the field it is on leaves
    /// nothing, and typing that goes on after the field was left is typing of its own.
    #[test]
    fn leaving_a_field_is_kept_as_its_commit() {
        let (first, second) = (ObjectId::new(4, 0), ObjectId::new(5, 0));
        let mut kept = KeptEdits::default();
        let pressed = || Command::Pointer {
            at: (1.0, 1.0),
            action: PointerAction::Pressed,
        };
        let mut sent = |command: Command, focus| {
            kept.sending(&[command]);
            assert_eq!(kept.answered(&[], focus), None);
        };
        sent(Command::Focused(FocusMove::Next), Some(first));
        sent(filled("a", "1"), None);
        sent(pressed(), Some(first));
        sent(filled("a", "12"), None);
        sent(pressed(), None);
        sent(filled("a", "123"), None);
        sent(Command::Focused(FocusMove::Next), Some(second));
        sent(filled("b", "2"), None);
        let (sent, _) = sent_again(&mut kept);
        let commit = Command::CommitField {
            field: QualifiedName::root("a"),
            by: Committing::Unstated,
        };
        assert_eq!(
            sent,
            texts(&[
                filled("a", "1"),
                filled("a", "12"),
                commit,
                filled("a", "123"),
                filled("b", "2")
            ])
        );
    }

    /// A save and a print commit what was typed whether or not they go ahead, so an undo after a
    /// refused save takes back in the new worker what it took back in the dead one.
    #[test]
    fn a_refused_save_still_commits_what_was_typed() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let refused = Event::Refused {
            document: DOCUMENT,
            operation: Operation::Save,
            notes: Vec::new(),
        };
        let _ = exchange(&mut kept, Command::Save, &[refused]);
        let _ = exchange(&mut kept, Command::Undo, &[]);
        let (sent, _) = sent_again(&mut kept);
        assert_eq!(sent.len(), 3, "{sent:?}");
        assert!(sent[1].contains("CommitField"), "{sent:?}");
    }

    /// An edit not done because another question waits is named; one that was done and only
    /// reported on is sent, whatever waits.
    #[test]
    fn an_edit_done_beside_a_waiting_question_is_sent_again() {
        let reported = |note: &str| Event::Reported {
            document: DOCUMENT,
            page: None,
            notes: vec![note.to_owned()],
        };
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, Command::Save, &[asking(1)]);
        let _ = exchange(
            &mut kept,
            filled("done", "1"),
            &[reported("a script raised an error")],
        );
        let passed_over = format!("The edit was not done: {ONE_QUESTION_AT_A_TIME}");
        let _ = exchange(&mut kept, filled("passed", "1"), &[reported(&passed_over)]);
        let (sent, said) = sent_again(&mut kept);
        assert_eq!(sent, texts(&[filled("done", "1")]));
        assert!(said.is_some_and(|said| said.contains("the field passed")));
    }

    /// A yes on its way as the worker died is a yes: the edit is sent with the levels off, and is
    /// not asked about a second time.
    #[test]
    fn an_edit_allowed_as_the_worker_died_is_not_asked_about_again() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[asking(1)]);
        kept.sending(&[answer(true, 1)]);
        let _ = kept.worker_died();
        kept.opened(Shown::ItsOwn);
        let commands = kept
            .next_exchange(
                DOCUMENT,
                RestrictionPolicy::default(),
                RestrictionOverride::NONE,
            )
            .expect("the list");
        let at = |wanted: &str| {
            texts(&commands)
                .iter()
                .position(|command| command.contains(wanted))
                .expect("it is sent")
        };
        assert!(
            at("SetField") < commands.len().saturating_sub(2),
            "{commands:?}"
        );
        assert_eq!(kept.answered(&[], None).as_deref(), Some(RESTORED));
    }

    /// Every exchange that sends the list is small enough to be written whole while the worker
    /// waits to answer, however large one command is, and loses none of it.
    #[test]
    fn a_large_edit_goes_alone() {
        let mut kept = KeptEdits::default();
        let large = "x".repeat(20 * 1024);
        for text in [&large, "1", &large, "2"] {
            let _ = exchange(&mut kept, filled("a", text), &[]);
        }
        let _ = kept.worker_died();
        kept.opened(Shown::ItsOwn);
        let mut sizes = Vec::new();
        while let Some(commands) = kept.next_exchange(
            DOCUMENT,
            RestrictionPolicy::default(),
            RestrictionOverride::NONE,
        ) {
            let edits = commands
                .iter()
                .filter(|command| matches!(command, Command::Edit(_)));
            sizes.push(edits.count());
            let _ = kept.answered(&[], None);
        }
        assert_eq!(sizes, [2, 2]);
    }

    /// **A second death while the list is being sent ends it**: the edits are named, and the next
    /// worker is sent none of them.
    #[test]
    fn a_second_death_names_the_edits_and_tries_no_more() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("name", "1"), &[]);
        let _ = kept.worker_died();
        kept.opened(Shown::ItsOwn);
        let _ = kept.next_exchange(
            DOCUMENT,
            RestrictionPolicy::default(),
            RestrictionOverride::NONE,
        );
        let death = kept.worker_died();
        assert!(death.lost);
        assert!(death.said[0].contains("the field name"), "{death:?}");
        kept.opened(Shown::ItsOwn);
        assert!(!kept.is_restoring());
        assert!(
            kept.next_exchange(
                DOCUMENT,
                RestrictionPolicy::default(),
                RestrictionOverride::NONE
            )
            .is_none()
        );
    }

    /// A worker that dies before it has the document was sent nothing, so the list is still owed.
    #[test]
    fn a_death_before_the_file_opened_keeps_the_list() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let _ = kept.worker_died();
        let (sent, _) = sent_again(&mut kept);
        assert_eq!(sent, texts(&[filled("a", "1")]));
    }

    /// **Edits are not made in a file that changed under them**, and another document in the window
    /// has none of them.
    #[test]
    fn another_file_is_sent_nothing() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        kept.scripts_answered(true);
        let _ = kept.worker_died();
        let said = kept.handed_again(false, Vec::new).expect("said");
        assert!(
            said.contains("changed") && said.contains("the field a"),
            "{said}"
        );
        assert!(kept.scripts_answered_again(DOCUMENT).is_none());
        kept.opened(Shown::ItsOwn);
        assert!(!kept.is_restoring());

        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        kept.opened(Shown::Another);
        assert!(kept.worker_died().lost, "nothing to send");
    }

    /// **Past the bound nothing is kept, which is said once, as it is passed.**
    #[test]
    fn the_bound_is_said_when_it_is_passed() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let large = Command::Edit(Edit::Attach {
            bytes: vec![0; MOST_BYTES].into(),
            name: "large.bin".to_owned(),
            description: None,
            mime: None,
            home: viewer_core::AttachHome::Document,
        });
        assert_eq!(
            exchange(&mut kept, large, &[]).as_deref(),
            Some(Stopped::TooMuch.said())
        );
        assert_eq!(exchange(&mut kept, filled("b", "2"), &[]), None);
        let death = kept.worker_died();
        assert!(death.lost);
        for name in ["the field a", "large.bin", "the field b"] {
            assert!(death.said[0].contains(name), "{death:?}");
        }
    }

    /// Imported form data is in the worker's log and is no command of a person's, so the list would
    /// count an undo into the wrong place.
    #[test]
    fn an_import_ends_the_keeping() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let supplied = Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(b"%FDF-1.2".to_vec()),
        };
        assert_eq!(
            exchange(&mut kept, supplied, &[]).as_deref(),
            Some(Stopped::Imported.said())
        );
        assert!(kept.worker_died().lost);
    }

    /// An import that ended the worker is in no log, so what was done before it is made again, and
    /// the import is named.
    #[test]
    fn an_import_that_ended_the_worker_does_not_take_the_edits_with_it() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        kept.sending(&[Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(b"%FDF-1.2".to_vec()),
        }]);
        let (sent, said) = sent_again(&mut kept);
        assert_eq!(sent, texts(&[filled("a", "1")]));
        assert!(said.is_some_and(|said| said.contains("the form data you imported")));
    }

    /// **A point is a place on the page it was put on**: the viewport and the view it was measured
    /// in go ahead of it, and the reader's own come back at the end.
    #[test]
    fn a_point_is_sent_with_the_view_it_was_measured_in() {
        let mut kept = KeptEdits::default();
        let resize = |width| Command::Resize {
            width,
            height: 100,
            scale: 1.0,
        };
        let _ = exchange(&mut kept, resize(300), &[]);
        kept.looked(page(2));
        let note = Command::Edit(Edit::Note {
            at: (5.0, 5.0),
            text: "n".to_owned(),
        });
        let _ = exchange(&mut kept, note, &[]);
        let _ = exchange(&mut kept, resize(500), &[]);
        kept.looked(page(4));
        let (sent, _) = sent_again(&mut kept);
        assert!(
            sent[0].contains("300") && sent[1].contains("page: 2"),
            "{sent:?}"
        );
        assert!(sent[2].contains("Note"), "{sent:?}");
        assert!(
            sent[3].contains("500") && sent[4].contains("page: 4"),
            "{sent:?}"
        );
    }

    /// A markup is over what was selected, so what selected it goes ahead of it; over a search's
    /// result no command says what, and the keeping ends.
    #[test]
    fn a_markup_is_sent_with_the_selection_it_is_over() {
        let markup = || {
            Command::Edit(Edit::Markup {
                kind: Markup::Highlight,
                colour: [1.0, 1.0, 0.0],
            })
        };
        let mut kept = KeptEdits::default();
        assert_eq!(exchange(&mut kept, markup(), &[]), None);
        assert!(kept.worker_died().lost, "nothing was selected or marked");

        let point = |at, action| Command::Pointer { at, action };
        let drag = [
            point((1.0, 1.0), PointerAction::Pressed),
            point((9.0, 1.0), PointerAction::Dragged),
            point((9.0, 1.0), PointerAction::Released),
        ];
        kept.sending(&drag);
        let _ = kept.answered(&[], None);
        let _ = exchange(&mut kept, markup(), &[]);
        let (sent, _) = sent_again(&mut kept);
        let [pressed, dragged, released] = drag;
        assert_eq!(
            sent,
            texts(&[
                pressed,
                dragged,
                markup(),
                released,
                Command::Select(Selection::None),
            ])
        );

        let find = Command::Find(viewer_core::Find::Continue);
        let _ = exchange(&mut kept, find, &[]);
        assert_eq!(
            exchange(&mut kept, markup(), &[]).as_deref(),
            Some(Stopped::Selected.said())
        );
    }

    /// An edit shares its exchange with more typing in its field alone.
    #[test]
    fn an_edit_goes_apart_from_what_could_be_refused_beside_it() {
        assert_eq!(
            together(&[filled("a", "1"), filled("a", "12"), committed("a")]),
            2
        );
        assert_eq!(together(&[filled("a", "1"), filled("b", "2")]), 1);
        assert_eq!(
            together(&[committed("a"), Command::Save, filled("b", "2")]),
            2
        );
        let left = || Command::Focused(FocusMove::Next);
        assert_eq!(
            together(&[committed("a"), left(), left()]),
            2,
            "the focus is answered for one move of it"
        );
        assert_eq!(together(&[]), 0);
    }

    /// Answers go ahead of the rest of the list, which the worker may be waiting on; an edit and
    /// form data wait behind it.
    #[test]
    fn an_answer_goes_ahead_of_the_list() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let _ = kept.worker_died();
        kept.opened(Shown::ItsOwn);
        let scripts = Command::AnswerScripts {
            document: DOCUMENT,
            proceed: true,
        };
        assert!(kept.goes_first(scripts).is_none());
        assert!(kept.goes_first(filled("b", "2")).is_some());
        let commands = kept
            .next_exchange(
                DOCUMENT,
                RestrictionPolicy::default(),
                RestrictionOverride::NONE,
            )
            .expect("the answer");
        assert!(matches!(commands[..], [Command::AnswerScripts { .. }]));
        assert_eq!(kept.answered(&[], None), None);
        let commands = kept
            .next_exchange(
                DOCUMENT,
                RestrictionPolicy::default(),
                RestrictionOverride::NONE,
            )
            .expect("the list");
        assert!(matches!(commands[0], Command::Restrict(_)));

        // One given while the last of the list is out goes in an exchange of its own.
        let answer = || Command::AnswerScripts {
            document: DOCUMENT,
            proceed: false,
        };
        assert!(kept.goes_first(answer()).is_none());
        assert_eq!(kept.answered(&[], None), None);
        let last = kept
            .next_exchange(
                DOCUMENT,
                RestrictionPolicy::default(),
                RestrictionOverride::NONE,
            )
            .expect("the answer");
        assert_eq!(texts(&last), texts(&[answer()]));
        assert_eq!(kept.answered(&[], None).as_deref(), Some(RESTORED));
    }
}

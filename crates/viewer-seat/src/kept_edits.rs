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
//! [`Command::CommitField`], [`Command::CancelField`], [`Command::Undo`], [`Command::Redo`],
//! [`Command::BackTo`] and [`Command::TakeOut`], in the order they were sent. An undo is kept as an
//! undo rather than by removing what it took back, because what one step of an undo is, is the
//! viewer's to decide, and the redo a person can still ask for is then there as well. **One that
//! crossed no edit of the person's is not kept** ([`Event::PassedNoEdit`]): what it took back, a
//! button's reset or a script's work, is not in the new worker's log, and there it would take back
//! an edit instead (ADR 10167).
//!
//! **Never kept is a command that does something outside the document's log.** A save would write a
//! second file; an answer is about a question the dead viewer asked; a file supplied or fetched
//! would be imported twice, or be read again and be another file by then; a press, an activation
//! and an extraction perform the document's actions. A file the person attached or chose *is* kept,
//! as the bytes its command carried, so the path is not read again.
//!
//! # Since the file was opened, and not since the last save
//!
//! A save is written beside the document and never over it (`viewer_host::saving`), so the file
//! another worker opens holds none of what was saved. Sending only what came after the save would
//! show the person their document without the saved half, and the next save would write a file
//! without it. So a save drops nothing here; it is remembered as a place in the list, and the new
//! worker is told there that what it holds is on disk ([`Command::OnDisk`], ADR 9937). Its own word
//! about unsaved work is then right, for whatever changes the document afterwards.
//!
//! # What waits, and which document it waits for
//!
//! A command given while the worker is busy is held by the window and is not in the list yet. It was
//! given for the document in front then. [`Handed`] says what of it goes to another worker, and
//! [`KeptEdits::opened`] where another document has taken the place, so that an edit, an answer, a
//! password or a save reaches the document it was meant for or none (ADR 9993).
//!
//! # What ends the keeping
//!
//! The list is worth something only whole: an undo counts back through it, and an annotation it made
//! is named by the number its place in the list gives it. So where one entry cannot be kept, none is
//! ([`Stopped`]), and that is said when it happens rather than when the worker dies.

mod list;
mod unwritten;

pub use list::{Codec, List, Unlisted};

use std::fmt::Write as _;

use pdf_model::restriction::Operation;
use pdf_model::view::{Entered, QualifiedName};
use pdf_syntax::ObjectId;
use viewer_core::{
    A_READ_ONLY_PRESS, AttachHome, Command, Committing, DocumentId, Edit, Event, Marking, Moment,
    ONE_QUESTION_AT_A_TIME, PointerAction, Printing, Purpose, QuestionNumber, RestrictionLevel,
    RestrictionOverride, RestrictionPolicy, RestrictionScope, SaveNumber, Selection, Viewing,
};

/// How many saves wait for the window to say that their bytes are on the disk. One that failed is
/// never spoken of, so past this the oldest is let go, and its edits count as in no file.
const SAVES_WAITING: usize = 16;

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

/// What is said once changes an earlier sitting left unsaved were put back.
pub const ARE_BACK: &str =
    "the changes that were not saved are made again; undo takes them out, and nothing is saved yet";

/// What a window says of a save the dead worker never answered.
pub const SAVE_UNANSWERED: &str = "the save you asked for was not answered before the confined viewer ended, and nothing was \
     written: save again";

/// What a window says where making a change again asked for something outside the document.
pub const WITHHELD: &str = "a link, a form, a file or a clip the document asked for while it was \
                            being put back as it was is passed over: it was asked for the first time";

/// What a window says where the worker ended while it read what the document says of itself, which
/// is the most likely place for a hostile signature to end one. It is not asked for again, so that
/// one signature cannot end every worker (ADR 9994).
pub const REPORT_UNANSWERED: &str = "the confined viewer ended while it was making its report on this document, and is not asked \
     for it again: nothing was said of the document's signatures, nor whether they hold";

/// What an import of form data the dead worker never answered is called.
const IMPORT: &str = "the form data you imported";

/// What form data is called that came for the document and had not been given to the worker.
const ARRIVED: &str = "form data that had arrived for the document";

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

    /// The same as the reason nothing is written down of them any more (`viewer_host::left_unsaved`).
    #[must_use]
    pub const fn unlisted(self) -> &'static str {
        match self {
            Self::TooMuch => "there are more of them than are written down",
            Self::Imported => "form data was imported, and that is not written down",
            Self::Selected => "words a search had found were marked, and that is not written down",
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

/// Which of the commands waiting in a window go with what has gone: each was given for a document,
/// and is carried out in no other (ADR 9993).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goes {
    /// The answers to what the last worker asked, and the word for a save it made. The document is the
    /// same and has its edits.
    Answers,
    /// Those, the changes and the saves: the document is the same, and the edits they rest on are
    /// lost.
    Changes,
    /// Everything done to the document or for it: the new worker has another one open.
    Everything,
    /// The same where another document opened in a viewer that goes on, which tells by itself an
    /// answer that names its question.
    AllButAnswers,
}

impl Goes {
    /// Whether `command` goes.
    #[must_use]
    pub fn takes(self, command: &Command) -> bool {
        let answers = is_for_the_last_worker(command);
        match self {
            Self::Answers => answers,
            Self::Changes => answers || is_a_change(command) || writes_the_document(command),
            Self::Everything => answers || is_about_the_document(command),
            Self::AllButAnswers => {
                !matches!(command, Command::InAnswerTo { .. }) && is_about_the_document(command)
            }
        }
    }
}

/// What a new worker handed the window's file means for what waited ([`KeptEdits::handed_again`]).
#[derive(Debug, Default, PartialEq)]
pub struct Handed {
    /// What the window says, where something is not made again.
    pub said: Option<String>,
    /// Whether what the document held is gone.
    pub lost: bool,
    /// Whether the document that opens is the one the last worker showed, as it was.
    pub same: bool,
    /// The view to go back to in place of the last one seen, which was of a document embedded in
    /// the file: where the reader was in the file itself as they left it.
    pub view: Option<Viewing>,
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
    /// [`Command::BackTo`]. A moment is counted in the person's edits, so that it names the same one
    /// in a worker in which no script ran (ADR 11257).
    BackTo(Moment),
    /// [`Command::TakeOut`].
    TakeOut(Moment),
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

/// A selection made in the window, with what it was made under.
#[derive(Debug, Clone, Copy, Default)]
struct Choice {
    /// What was selected.
    chosen: Chosen,
    /// The page and viewport it was made on.
    made_on: Option<Seen>,
    /// The reader's levels then.
    under: RestrictionPolicy,
}

/// The pointer's button, as far as a selection hangs on it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Button {
    /// It is up, or it went down where a drag selects nothing.
    #[default]
    Idle,
    /// It went down here, and a drag selects from here.
    DownAt((f32, f32)),
    /// It went down on what the viewer put to the person first, and is not pressed for the viewer:
    /// a drag moves the end of the selection that stood before.
    Held,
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
    /// The reader's levels as it was sent.
    under: RestrictionPolicy,
    /// The reader's levels as what it is measured against was made: a selection may be older than
    /// the markup over it, and the levels changed between the two.
    placed_under: RestrictionPolicy,
}

impl Kept {
    /// A command measured against nothing, sent `under` the reader's levels.
    const fn plain(act: Act, under: RestrictionPolicy) -> Self {
        Self {
            act,
            seen: None,
            chosen: Chosen::Nothing,
            under,
            placed_under: under,
        }
    }

    /// The field it is about.
    const fn field(&self) -> Option<&QualifiedName> {
        match &self.act {
            Act::Edit(Edit::SetField { field, .. } | Edit::ChooseFile { field, .. })
            | Act::Commit(field, _)
            | Act::Cancel(field) => Some(field),
            Act::Edit(_)
            | Act::Undo
            | Act::Redo
            | Act::BackTo(_)
            | Act::TakeOut(_)
            | Act::Left
            | Act::CommitsAll => None,
        }
    }

    /// The bytes it holds, near enough to bound them.
    fn weight(&self) -> usize {
        let text = match &self.act {
            Act::Edit(edit) => match edit {
                Edit::SetField { field, value } | Edit::Turn { field, value, .. } => {
                    field.len().saturating_add(match value {
                        Entered::Text(text) => text.len(),
                        Entered::Chosen(rows) => rows.len().saturating_mul(size_of::<usize>()),
                        Entered::Cleared | Entered::Selected(_) => 0,
                    })
                }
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
                Edit::SetInformation { key, value } => key
                    .len()
                    .saturating_add(value.as_ref().map_or(0, String::len)),
                Edit::TakeOutMetadata { name } => {
                    name.namespace.len().saturating_add(name.local.len())
                }
                Edit::SetFreeText { text, .. }
                | Edit::SetNoteText { text, .. }
                | Edit::Note { text, .. }
                | Edit::Reply { text, .. } => text.len(),
                Edit::Comments { annotations, .. } => {
                    annotations.len().saturating_mul(size_of::<ObjectId>())
                }
                Edit::Pages {
                    which: viewer_core::WhichPages::These(pages),
                    ..
                } => size_of_val(pages.as_slice()),
                Edit::Redact {
                    at: Marking::Places { words, places },
                    ..
                } => places
                    .iter()
                    .map(|place| {
                        size_of::<viewer_core::Place>()
                            .saturating_add(size_of_val(place.quads.as_slice()))
                    })
                    .fold(words.len(), usize::saturating_add),
                Edit::Markup { .. }
                | Edit::Pages { .. }
                | Edit::Redact { .. }
                | Edit::DiscardRedactions
                | Edit::FreeText { .. }
                | Edit::State { .. }
                | Edit::Delete { .. }
                | Edit::Move { .. }
                | Edit::Resize { .. } => 0,
            },
            Act::Commit(field, _) | Act::Cancel(field) => field.len(),
            Act::Undo
            | Act::Redo
            | Act::BackTo(_)
            | Act::TakeOut(_)
            | Act::Left
            | Act::CommitsAll => 0,
        };
        text.saturating_add(size_of::<Self>())
    }

    /// What a person calls it, where it is an edit.
    fn name(&self) -> Option<String> {
        let Act::Edit(edit) = &self.act else {
            return None;
        };
        let name = match edit {
            Edit::SetField { field, .. } | Edit::Turn { field, .. } => {
                format!("what you entered in the field {field}")
            }
            Edit::ChooseFile { field, .. } => format!("the file you chose for the field {field}"),
            Edit::Markup { .. } => "a markup of selected text".to_owned(),
            Edit::Redact { .. } => "places you marked to be blacked out".to_owned(),
            Edit::Pages { .. } => "what you did to the pages".to_owned(),
            Edit::DiscardRedactions => "that you discarded the black-out marks".to_owned(),
            Edit::FreeText { .. } => "a text box".to_owned(),
            Edit::SetFreeText { .. } => "the text of a text box".to_owned(),
            Edit::SetNoteText { .. } => "the text of a note".to_owned(),
            Edit::Attach { name, .. } => format!("the attached file {name}"),
            Edit::Detach { name } => format!("the removal of the attached file {name}"),
            Edit::SetInformation { key, .. } => {
                format!(
                    "what you said of the document's {}",
                    crate::entry_names::spoken(key).to_lowercase()
                )
            }
            Edit::TakeOutMetadata { name } => format!(
                "the removal of {} from what is known about the document",
                crate::entry_names::spoken(&name.local).to_lowercase()
            ),
            Edit::Note { .. } => "a note".to_owned(),
            Edit::Reply { .. } => "a reply".to_owned(),
            Edit::State { .. } => "a review state".to_owned(),
            Edit::Delete { .. } => "the removal of an annotation".to_owned(),
            Edit::Comments { .. } => "what you changed of several comments".to_owned(),
            Edit::Move { .. } => "the move of an annotation".to_owned(),
            Edit::Resize { .. } => "the new size of an annotation".to_owned(),
        };
        Some(pdf_sandbox::untrusted::said(&name, NAME_BYTES))
    }

    /// The commands that do it again, in `commands`, each part at the levels it is done at.
    fn done_again(&self, commands: &mut Vec<Command>, told: &mut Told) {
        if self.is_placed() {
            told.tell(meanwhile(self.placed_under), commands);
            self.placed(commands);
        }
        told.tell(let_through(self.under), commands);
        self.acted(commands);
        if self.chosen != Chosen::Nothing {
            told.tell(meanwhile(self.placed_under), commands);
            self.chosen.let_go(commands);
        }
    }

    /// Whether [`Self::placed`] is anything.
    const fn is_placed(&self) -> bool {
        self.seen.is_some() || matches!(self.chosen, Chosen::All | Chosen::Swept(..))
    }

    /// What it is measured against: the view first where a point or a selection is measured in it.
    /// A markup's selection is made by what made it: everything on the page, or the drag, whose
    /// release waits for the markup.
    fn placed(&self, commands: &mut Vec<Command>) {
        if let Some(seen) = self.seen {
            commands.extend(seen.shown());
        }
        match self.chosen {
            Chosen::All => commands.push(Command::Select(Selection::All)),
            Chosen::Swept(from, to) => commands.extend([
                Command::Pointer {
                    at: from,
                    action: PointerAction::Pressed,
                },
                Command::Pointer {
                    at: to,
                    action: PointerAction::Dragged,
                },
            ]),
            Chosen::Nothing | Chosen::Unstated => {}
        }
    }

    /// The command itself.
    fn acted(&self, commands: &mut Vec<Command>) {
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
            Act::BackTo(at) => commands.push(Command::BackTo(*at)),
            Act::TakeOut(at) => commands.push(Command::TakeOut(*at)),
            Act::Left | Act::CommitsAll => {}
        }
    }
}

impl Chosen {
    /// The commands that end the selection once what is over it was done.
    fn let_go(self, commands: &mut Vec<Command>) {
        match self {
            Self::All => commands.push(Command::Select(Selection::None)),
            Self::Swept(_, to) => commands.extend([
                Command::Pointer {
                    at: to,
                    action: PointerAction::Released,
                },
                Command::Select(Selection::None),
            ]),
            Self::Nothing | Self::Unstated => {}
        }
    }
}

/// The levels `under` which a person had the document, for doing again what caused an action of the
/// document's own then: a press that chose text, a page gone back to.
///
/// **What a level withheld then is withheld again, and no question is put** (ADR 10009). Two levels
/// decide what an action does inside the document. At `on` a read-only annotation answers no
/// pointer; at any other it did, for a press the reader was first asked about chose nothing and is
/// in no list. And a script switches a locked layer at `off` and at `warn` alone. The other levels
/// stand before what leaves the document, which [`KeptEdits::withholds`] stops whatever they are.
fn meanwhile(under: RestrictionPolicy) -> RestrictionPolicy {
    let read_only = match under.level(Operation::ChangeReadOnly) {
        RestrictionLevel::On => RestrictionLevel::On,
        RestrictionLevel::Off | RestrictionLevel::Ask | RestrictionLevel::Warn => {
            RestrictionLevel::Off
        }
    };
    let_through(under).with(Operation::ChangeReadOnly, read_only)
}

/// The levels for an edit that was made `under` those of a person: off, since the edit was let
/// through or its question answered yes, but for the locked layers a script of its commit switches.
fn let_through(under: RestrictionPolicy) -> RestrictionPolicy {
    RestrictionPolicy::uniform(RestrictionLevel::Off).with(
        Operation::SwitchLockedLayer,
        under.level(Operation::SwitchLockedLayer),
    )
}

/// The levels a worker was last told while the list is sent, so that they are told where they change
/// and not at each command.
#[derive(Debug, Default)]
struct Told(Option<RestrictionPolicy>);

impl Told {
    /// Tells the worker `levels`, in `commands`, where it does not stand at them.
    fn tell(&mut self, levels: RestrictionPolicy, commands: &mut Vec<Command>) {
        if self.0 != Some(levels) {
            self.0 = Some(levels);
            commands.push(Command::Restrict(RestrictionScope::Window(levels)));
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

    /// Adds a command that waited in the window, where a person would miss it.
    fn waited(&mut self, command: &Command) {
        let name = match command.bare() {
            Command::Edit(edit) => {
                let under = RestrictionPolicy::default();
                return self.add(&Kept::plain(Act::Edit(edit.clone()), under));
            }
            Command::Save | Command::SaveFreshCopy { .. } => "a save",
            Command::Extract { .. } => "an attached file to be written out",
            Command::Archive(_) => "an archival copy",
            Command::Print(Printing::Start(_)) => "a print",
            command if imports(command) => ARRIVED,
            _ => return,
        };
        self.name(name.to_owned());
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
    /// It has been sent the list, and what the first edit of the exchange the dead worker did not
    /// answer is measured against: a view, and the drag that chose its text. The dead worker did
    /// answer those, so they are apart from the edit, and what they ask for was asked before.
    Placed,
    /// It has been sent the exchange the dead worker did not answer.
    SendingTheLast,
    /// It has answered that, and is owed the end of the drag and the reader's view, which are apart
    /// from the edit as [`Self::Placed`] is.
    LettingGo,
    /// It has been sent those.
    LetGo,
}

/// How far a worker that replaced another has come back to where the document was. What the
/// document asks for on the way was asked for before (ADR 9995).
#[derive(Debug, Clone, Copy, Default)]
struct ComingBack {
    /// Whether the document has opened in it, which a question about the document may hold up.
    opened: bool,
    /// Whether it was sent the reader's view.
    seen: bool,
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
    /// How many of `acts` were before each of the commands a save may answer.
    save_at: Vec<usize>,
    /// Whether a save itself is among the commands.
    saves: bool,
    /// Whether form data is, which ends the keeping once the worker has answered for it.
    imports: bool,
    /// Whether a view the reader goes back to is.
    views: bool,
    /// Whether the document's report is.
    reports: bool,
    /// The selection there was before the press among the commands, where there is one.
    before_press: Option<Choice>,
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
    /// The selection.
    chosen: Choice,
    /// The pointer's button.
    pressed: Button,
    /// The reader's levels last told, and what the document departs from them in.
    levels: (RestrictionPolicy, RestrictionOverride),
    /// The levels the new worker stands at while the list is sent.
    sent_at: Told,
    /// How many entries the last save that reached the disk wrote.
    written: Option<usize>,
    /// Where in the list each save stands whose bytes are not known to be on the disk, oldest
    /// first, by the number the worker gave it.
    saves: Vec<(SaveNumber, usize)>,
    /// What the person did that is in no file, by this side's own count, which goes on where the
    /// list is no longer kept.
    unwritten: unwritten::Unwritten,
    /// Whether the worker says its document holds unsaved work.
    worker_dirty: bool,
    /// Whether the worker has just been given again what its predecessor had, so that its word about
    /// unsaved work is due and was not passed on while it was given.
    restored: bool,
    /// Whether the events now read answer what was done before.
    replayed: bool,
    /// Whether what is made again was left unsaved by an earlier sitting ([`list`]).
    of_an_earlier_sitting: bool,
    /// Why the list was given up as the last worker ended, until what waits in the window has been
    /// given up with it.
    given_up: Option<&'static str>,
    /// Whether a document opened in the exchange whose events are being read.
    opening: bool,
    /// Whether the document is one embedded in the window's file, which a new worker does not open.
    embedded: bool,
    /// Where the reader was in the window's file as they left it for the embedded one.
    around: Option<Viewing>,
    /// Whether a document has opened here, so that what it asks for as it opens was asked for.
    was_open: bool,
    /// The way back to where the document was, while a new worker is on it.
    coming_back: Option<ComingBack>,
    /// Which document stands here, of those that have: what is asked about one is answered for no
    /// other.
    standing: u64,
    /// The selection the last edit was made over, to be let go behind it, and the levels it was
    /// made under.
    letting_go: (Chosen, RestrictionPolicy),
    /// The person's answer to whether the document's scripts run.
    scripts: Option<bool>,
    /// What goes to the worker ahead of the list, an exchange each.
    first: Vec<Command>,
    /// The fields that hide what is typed into them ([`Self::hides`]).
    hidden: std::collections::BTreeSet<QualifiedName>,
    /// [`Self::revision`].
    revision: u64,
}

/// Whether `command` may take the keyboard from the field it is in, so that the exchange that
/// carries it asks [`viewer_core::Query::Focus`] for [`KeptEdits::answered`].
#[must_use]
pub fn may_leave_a_field(command: &Command) -> bool {
    matches!(
        command.bare(),
        Command::Focused(_)
            | Command::Edit(Edit::Turn { .. })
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
    // An undo is the last of its exchange, whose answer says whether it crossed an edit.
    let stepped = held
        .iter()
        .position(|command| {
            matches!(
                command,
                Command::Undo | Command::Redo | Command::BackTo(_) | Command::TakeOut(_)
            )
        })
        .map(|at| at.saturating_add(1));
    [edit, left, selects, stepped]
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
            self.out.save_at.push(self.out.acts.len());
            return;
        }
        match command.bare() {
            Command::Edit(edit) => self.send_edit(edit),
            Command::CommitField { field, by } => {
                self.send_plain(Act::Commit(field.clone(), *by));
            }
            Command::CancelField { field } => self.send_plain(Act::Cancel(field.clone())),
            Command::Undo => self.send_plain(Act::Undo),
            Command::Redo => self.send_plain(Act::Redo),
            Command::BackTo(at) => self.send_plain(Act::BackTo(*at)),
            Command::TakeOut(at) => {
                self.send_plain(Act::CommitsAll);
                self.send_plain(Act::TakeOut(*at));
            }
            Command::Save | Command::SaveFreshCopy { .. } | Command::SaveRevocation => {
                self.send_plain(Act::CommitsAll);
                self.out.saves = true;
                self.out.save_at.push(self.out.acts.len());
            }
            // What is printed is the committed value, as what is saved is.
            Command::Print(Printing::Start(_)) => self.send_plain(Act::CommitsAll),
            Command::Focused(_) => self.send_plain(Act::Left),
            Command::Restrict(RestrictionScope::Window(levels)) => self.levels.0 = *levels,
            Command::Restrict(RestrictionScope::Document(departures)) => {
                self.levels.1 = *departures;
            }
            Command::Resize {
                width,
                height,
                scale,
            } => self.extent = Some((*width, *height, *scale)),
            Command::Select(Selection::All) => self.choose(Chosen::All, self.seen()),
            Command::Select(Selection::None) => self.choose(Chosen::Nothing, None),
            Command::Select(Selection::Between { from, to }) => {
                self.choose(Chosen::Swept(*from, *to), self.seen());
            }
            // A fragment may have a word selected as the document opens (Annex O's `search`).
            Command::Find(_)
            | Command::Open {
                fragment: Some(_), ..
            } => self.choose(Chosen::Unstated, None),
            Command::Pointer { at, action } => self.send_pointer(*at, *action),
            Command::View(_) => self.out.views = true,
            Command::Report => self.out.reports = true,
            command if imports(command) => self.out.imports = true,
            _ => {}
        }
    }

    /// Whether the exchange out with the worker holds a change to the document it has not answered.
    #[must_use]
    pub fn a_change_is_out(&self) -> bool {
        self.out.acts.iter().any(|kept| {
            matches!(
                kept.act,
                Act::Edit(_) | Act::Undo | Act::Redo | Act::BackTo(_) | Act::TakeOut(_)
            )
        })
    }

    /// Whether the document holds a change of the person's that no save here has written, whatever
    /// the worker says of it: what a close asks beside the unsaved mark (ADR 11196).
    #[must_use]
    pub fn a_change_is_unwritten(&self) -> bool {
        self.a_change_is_out() || self.unwritten.any()
    }

    /// The levels the document is read under, its own departures included.
    fn under(&self) -> RestrictionPolicy {
        self.levels.0.under(self.levels.1)
    }

    /// Something measured against nothing goes out.
    fn send_plain(&mut self, act: Act) {
        self.out.acts.push(Kept::plain(act, self.under()));
    }

    /// The selection is `chosen` from here on, made on what `made_on` shows.
    fn choose(&mut self, chosen: Chosen, made_on: Option<Seen>) {
        self.chosen = Choice {
            chosen,
            made_on,
            under: self.under(),
        };
    }

    /// An edit goes out, with the view and the selection it is measured against.
    ///
    /// A button turned is kept as its value alone: what its action did is not done a second time
    /// for a worker that died, as an activation's is not, and the focus it took left the field it
    /// was in.
    fn send_edit(&mut self, edit: &Edit) {
        if let Edit::Turn { field, value, .. } = edit {
            self.send_plain(Act::Left);
            self.send_plain(Act::Edit(Edit::SetField {
                field: field.clone(),
                value: value.clone(),
            }));
            return;
        }
        let mut kept = Kept::plain(Act::Edit(edit.clone()), self.under());
        match edit {
            Edit::Markup { .. }
            | Edit::Redact {
                at: Marking::Selected,
                ..
            } => {
                let Choice {
                    chosen,
                    made_on,
                    under,
                } = self.chosen;
                kept.placed_under = under;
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
            // The page in front is the one of then.
            | Edit::Pages { .. }
            | Edit::Redact {
                at: Marking::Area { .. },
                ..
            }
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
                self.out.before_press = Some(self.chosen);
                self.pressed = Button::DownAt(at);
                self.choose(Chosen::Nothing, self.seen());
                self.send_plain(Act::Left);
            }
            // A move with the button down is a drag in the viewer as well.
            PointerAction::Moved => {}
            PointerAction::Dragged => match self.pressed {
                Button::DownAt(from) if from != at => {
                    let Choice { made_on, under, .. } = self.chosen;
                    self.chosen = if made_on == self.seen() {
                        Choice {
                            chosen: Chosen::Swept(from, at),
                            made_on,
                            under,
                        }
                    } else {
                        Choice {
                            chosen: Chosen::Unstated,
                            made_on: None,
                            under,
                        }
                    };
                }
                Button::Held if self.chosen.chosen != Chosen::Nothing => {
                    self.choose(Chosen::Unstated, None);
                }
                Button::Idle | Button::DownAt(_) | Button::Held => {}
            },
            PointerAction::Released => self.pressed = Button::Idle,
        }
    }

    /// The press just answered was not made: the viewer holds it behind a question about what it
    /// landed on, or passed it over (ADR 4177). The selection there was stands.
    fn the_press_was_held(&mut self, before: Choice) {
        self.chosen = before;
        self.pressed = match before.chosen {
            // A drag goes on from where that one began.
            Chosen::Swept(from, _) if before.made_on == self.seen() => Button::DownAt(from),
            Chosen::Nothing | Chosen::All | Chosen::Swept(..) | Chosen::Unstated => Button::Held,
        };
    }

    /// The viewport and the view as they are now, where both are known.
    fn seen(&self) -> Option<Seen> {
        Some(Seen {
            extent: self.extent?,
            view: self.view?,
        })
    }

    /// The worker's view came to `view` by itself, as a page it was reading arrived, before the exchange
    /// that is out reached it: what that one places by the viewport is placed there.
    pub fn moved_meanwhile(&mut self, view: Viewing) {
        if self.phase != Phase::Together || self.view.is_none_or(|before| before == view) {
            return;
        }
        for kept in &mut self.out.acts {
            // A markup is over text chosen earlier, in the view of then.
            if kept.chosen == Chosen::Nothing
                && let Some(seen) = kept.seen.as_mut()
            {
                seen.view = view;
            }
        }
        if self.out.before_press.is_some()
            && let Some(made_on) = self.chosen.made_on.as_mut()
        {
            made_on.view = view;
        }
    }

    /// The worker answered with the view at `view`, whether or not the page there is drawn yet: what
    /// a person does next is measured in it.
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
        self.replayed = self.comes_back(events);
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
            Phase::Placed | Phase::LettingGo => {
                self.replayed = true;
                None
            }
            Phase::SendingTheLast => {
                self.replayed = false;
                self.settle(events, focus);
                if self.lets_go_apart() {
                    self.phase = Phase::LettingGo;
                    return None;
                }
                Some(self.finished())
            }
            Phase::LetGo => {
                self.replayed = true;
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

    /// Whether the exchange answered with `events` is on the way back to where the document was in a
    /// worker that has gone: until it is open again and the reader's view is on the screen.
    fn comes_back(&mut self, events: &[Event]) -> bool {
        let Some(way) = self.coming_back.as_mut() else {
            return false;
        };
        way.opened |= events
            .iter()
            .any(|event| matches!(event, Event::Opened { .. }));
        way.seen |= self.out.views;
        if way.opened && way.seen {
            self.coming_back = None;
        }
        true
    }

    /// Whether what follows the exchange the dead worker did not answer is sent apart from it: a
    /// drag is to be ended, or a view gone back to that this worker has not shown.
    fn lets_go_apart(&self) -> bool {
        self.letting_go.0 != Chosen::Nothing || self.coming_back.is_some()
    }

    /// The list is with the new worker: what is said of it.
    fn finished(&mut self) -> String {
        self.phase = Phase::Together;
        self.restored = true;
        let restored = if std::mem::take(&mut self.of_an_earlier_sitting) {
            ARE_BACK
        } else {
            RESTORED
        };
        match std::mem::take(&mut self.untold).list() {
            Some(names) => format!("{restored}. Not made again: {names}"),
            None => restored.to_owned(),
        }
    }

    /// Takes in what became of the exchange out: what the worker carried out is kept.
    fn settle(&mut self, events: &[Event], focus: Option<ObjectId>) {
        let Out {
            acts,
            granted,
            save_at,
            imports,
            before_press,
            ..
        } = std::mem::take(&mut self.out);
        if let Some(before) = before_press.filter(|_| events.iter().any(holds_the_press)) {
            self.the_press_was_held(before);
        }
        // A button turned does what its action says in the same exchange, and that may ask or be
        // refused of its own: of a field's value, only the two levels it is given under speak.
        let fills = acts
            .iter()
            .any(|kept| matches!(kept.act, Act::Edit(Edit::SetField { .. })));
        let about = |operation: Operation| {
            !fills || matches!(operation, Operation::FillInForm | Operation::ChangeReadOnly)
        };
        let asking = events.iter().find_map(|event| match event {
            // §12.11.6's question is about a file that is not open, on which no edit waits.
            Event::Asking {
                operation, number, ..
            } if *operation != Operation::Process && about(*operation) => Some(*number),
            _ => None,
        });
        let refused = events
            .iter()
            .any(|event| matches!(event, Event::Refused { operation, .. } if about(*operation)));
        let passed_no_edit = events
            .iter()
            .any(|event| matches!(event, Event::PassedNoEdit { .. }));
        let held_in_place = events
            .iter()
            .any(|event| matches!(event, Event::HeldInPlace { .. }));
        // An edit that would ask while another question waits is not done, and is said in a report.
        let passed_over = events.iter().any(|event| {
            matches!(event, Event::Reported { notes, .. }
                if notes.iter().any(|note| note.contains(ONE_QUESTION_AT_A_TIME)))
        });
        let mut saves = events.iter().filter_map(Event::save);
        if granted && let Some((_, kept)) = self.asked.take() {
            self.push(kept);
        }
        let mut held = false;
        let sent = acts.len();
        for (index, kept) in acts.into_iter().enumerate() {
            for _ in save_at.iter().filter(|at| **at == index) {
                self.saved_here(saves.next());
            }
            if kept.act == Act::Left {
                self.left(focus);
            } else if passed_no_edit && matches!(kept.act, Act::Undo | Act::Redo | Act::BackTo(_))
                || held_in_place && matches!(kept.act, Act::TakeOut(_))
            {
                // What it took back or gave back is not in the list.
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
        for _ in save_at.iter().filter(|at| **at == sent) {
            self.saved_here(saves.next());
        }
        // Asked of a widget the view does not show, the worker answers none, and it is there still.
        if focus.is_some() {
            self.focus = focus;
        }
        if imports {
            // Whether the file held a value the document took is the worker's word alone.
            self.unwritten.changed();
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

    /// The place in the list of the save of that number, where one answered.
    ///
    /// Where fewer saves answered than were asked for, a save is given the place of the earliest
    /// command it may answer, and a number that already has a place keeps it: the worker chooses
    /// the numbers, and one it gives twice counts no edit as written that the first did not hold.
    fn saved_here(&mut self, save: Option<SaveNumber>) {
        let Some(save) = save else { return };
        self.unwritten.saving(save, SAVES_WAITING);
        if self.stopped.is_some() || self.saves.iter().any(|(known, _)| *known == save) {
            return;
        }
        if self.saves.len() >= SAVES_WAITING {
            self.saves.remove(0);
        }
        self.saves.push((save, self.entries.len()));
    }

    /// Keeps a command the worker carried out.
    fn push(&mut self, kept: Kept) {
        if kept.act == Act::CommitsAll {
            self.commit_the_typed(|_| true);
            return;
        }
        self.count(&kept.act);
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

    /// Counts what the worker carried out among the person's steps.
    fn count(&mut self, act: &Act) {
        self.revision = self.revision.wrapping_add(1);
        match act {
            Act::Edit(Edit::SetField { field, .. }) => self.unwritten.typed(field),
            // A taking out is an entry of the log like any other: an undo puts back what went.
            Act::Edit(_) | Act::TakeOut(_) => self.unwritten.changed(),
            Act::Commit(field, _) => self.unwritten.committed(field),
            Act::Cancel(field) => self.unwritten.cancelled(field),
            Act::Undo => self.unwritten.undo(),
            Act::Redo => self.unwritten.redo(),
            Act::BackTo(_) => self.unwritten.went_back(),
            Act::Left | Act::CommitsAll => {}
        }
    }

    /// Keeps a commit of each field typed into while the focus was where `ends` answers for.
    fn commit_the_typed(&mut self, ends: impl Fn(Option<ObjectId>) -> bool) {
        let (ended, going_on) = std::mem::take(&mut self.typed)
            .into_iter()
            .partition(|(_, typed_at)| ends(*typed_at));
        self.typed = going_on;
        let ended: Vec<(QualifiedName, Option<ObjectId>)> = ended;
        for (field, _) in ended {
            self.unwritten.committed(&field);
            self.store(Kept::plain(
                Act::Commit(field, Committing::Unstated),
                self.under(),
            ));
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
        self.revision = self.revision.wrapping_add(1);
        self.entries.push(kept);
    }

    /// Lets the list go, keeping the names of what was in it.
    fn stop(&mut self, why: Stopped) {
        if self.stopped.is_some() {
            return;
        }
        self.stopped = Some(why);
        self.revision = self.revision.wrapping_add(1);
        for kept in std::mem::take(&mut self.entries) {
            self.dropped.add(&kept);
        }
        self.bytes = 0;
        self.typed.clear();
        self.saves.clear();
        self.written = None;
    }

    /// The bytes `save` answered with are on the disk. A number no save here has changes nothing.
    pub fn saved(&mut self, save: SaveNumber) {
        self.unwritten.saved(save);
        self.revision = self.revision.wrapping_add(1);
        let Some(at) = self.saves.iter().position(|(known, _)| *known == save) else {
            return;
        };
        // The newest file is the one the list is measured against (`Command::Written`), so those
        // before it go with it.
        if let Some((_, place)) = self.saves.drain(..=at).next_back() {
            self.written = Some(place);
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
        if out.reports {
            death.said.push(REPORT_UNANSWERED.to_owned());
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
        // The new one made none of the dead one's saves, so nothing is waited for of them.
        self.saves.clear();
        self.unwritten.worker_died();
        self.first.clear();
        self.pressed = Button::Idle;
        self.focus = None;
        self.chosen = Choice::default();
        if self.is_restoring() || self.stopped.is_some() {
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
            embedded: self.embedded,
            around: self.around,
            was_open: self.was_open,
            coming_back: self.coming_back,
            standing: self.standing,
            levels: self.levels,
            revision: self.revision.wrapping_add(1),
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
        self.give_up(WINDOW_STOPPED)
    }

    /// The new worker is handed the file, which is `same` as the last was handed or has changed
    /// since. The edits are not made in a file they were not made in.
    ///
    /// `waiting` takes out of the window's own queue what goes ([`Goes::takes`]): each command there
    /// was given for the document that stood here. An answer is to a question the last worker asked.
    /// Where the edits are lost, a change or a save rests on them. Where another document opens, an
    /// annotation, a point or a page each names is another's (ADRs 9938, 9993).
    pub fn handed_again(
        &mut self,
        same: bool,
        waiting: impl FnOnce(Goes) -> Vec<Command>,
    ) -> Handed {
        let given_up = self.given_up.take();
        // A file that has changed is opened for the first time, and so is what it asks for (ADR 10064).
        self.was_open &= same;
        self.coming_back = self.was_open.then(ComingBack::default);
        let around = self.around.take();
        let (why, view) = if std::mem::take(&mut self.embedded) {
            self.view = around;
            (
                "they were made in a document embedded in this file, and the file is what is open \
                 again",
                around,
            )
        } else if !same {
            ("the file on the disk has changed since you made them", None)
        } else if let Some(why) = given_up {
            for command in waiting(Goes::Changes) {
                self.untold.waited(&command);
            }
            let said = self.give_up(why);
            return Handed {
                lost: said.is_some(),
                said,
                same: true,
                view: None,
            };
        } else {
            let arrived = waiting(Goes::Answers).iter().any(imports);
            let mut said = None;
            if arrived && self.phase == Phase::Reopening {
                self.untold.name(ARRIVED.to_owned());
            } else if arrived {
                said = Some(format!(
                    "{ARRIVED} was not taken in, because the confined viewer that asked for it ended"
                ));
            }
            return Handed {
                said,
                lost: false,
                same: true,
                view: None,
            };
        };
        // Whether its scripts may run was answered about the other document.
        self.scripts = None;
        self.standing = self.standing.wrapping_add(1);
        for command in waiting(Goes::Everything) {
            self.untold.waited(&command);
        }
        let said = self.give_up(why);
        Handed {
            lost: said.is_some(),
            said,
            same: false,
            view,
        }
    }

    /// Which of the documents that have stood here stands here now, for a question that is answered
    /// later: a save asked for in one is made in no other. The same document in a worker that
    /// replaced another is the same.
    #[must_use]
    pub const fn standing(&self) -> u64 {
        self.standing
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
    ///
    /// Answers whether it took another's place in the window, in the worker that goes on. What waits
    /// there was done to the other, so the window takes [`Goes::AllButAnswers`] out and says of it
    /// that it was [`not_done`].
    #[must_use]
    pub fn opened(&mut self, shown: Shown) -> bool {
        let beside_another = std::mem::replace(&mut self.opening, true);
        self.was_open = true;
        match shown {
            Shown::ItsOwn => {
                if self.phase == Phase::Reopening {
                    self.phase = Phase::Sending(0);
                    self.sent_at = Told::default();
                }
                false
            }
            Shown::Embedded if beside_another => false,
            Shown::Embedded | Shown::Another => {
                let embedded = shown == Shown::Embedded;
                let left = if self.embedded {
                    self.around
                } else {
                    self.view
                };
                *self = Self {
                    extent: self.extent,
                    opening: true,
                    embedded,
                    around: left.filter(|_| embedded),
                    was_open: true,
                    standing: self.standing.wrapping_add(1),
                    // What a document departs from the window's levels in goes with it.
                    levels: (self.levels.0, RestrictionOverride::NONE),
                    revision: self.revision.wrapping_add(1),
                    ..Self::default()
                };
                true
            }
        }
    }

    /// Whether the list is being sent, so that what a person does waits behind it.
    #[must_use]
    pub const fn is_restoring(&self) -> bool {
        !matches!(self.phase, Phase::Together | Phase::Reopening)
    }

    /// Whether a worker that takes a dead one's place is behind it: it is opening the file, or has not
    /// been given everything the dead one held. What it answers meanwhile is an earlier state of the
    /// document, over which a window places no control and no note (ADR 10619).
    #[must_use]
    pub const fn is_behind(&self) -> bool {
        !matches!(self.phase, Phase::Together)
    }

    /// The changes a dead worker held that the one replacing it has not answered yet: until it has, what
    /// it says of what they change is older than what the window shows.
    fn owed(&self) -> impl Iterator<Item = &Edit> {
        let owed = self.phase != Phase::Together;
        self.entries
            .iter()
            .chain(&self.unanswered)
            .chain(&self.out.acts)
            .filter(move |_| owed)
            .filter_map(|kept| match &kept.act {
                Act::Edit(edit) => Some(edit),
                _ => None,
            })
    }

    /// The fields a new worker's answers are behind on, as `viewer_host::loading::fields_changed_behind`
    /// names those a queue is: a window writes nothing back into their controls (ADR 10619).
    #[must_use]
    pub fn fields_owed(&self) -> Vec<QualifiedName> {
        self.owed().filter_map(field_changed).cloned().collect()
    }

    /// The same of the words typed into `note`, whose editor keeps its own (ADR 10619).
    #[must_use]
    pub fn owes_words_to(&self, note: ObjectId) -> bool {
        self.owed()
            .any(|edit| matches!(edit, Edit::SetNoteText { annotation, .. } if *annotation == note))
    }

    /// The next exchange that sends the list, the worker being free; `None` where none is owed.
    ///
    /// **Every kept edit was let through by the reader's levels when it was made**, so it is sent
    /// with them off and is not asked about or refused a second time. What the document does by
    /// itself on the way, at a press or a page shown again, is done as it was at the reader's levels
    /// of then (`meanwhile`). `levels`, the reader's own, and `departures`, where this document's
    /// differ from them, are told again behind it, and ahead of the edit the dead worker did not
    /// answer, which nobody has judged.
    pub fn next_exchange(
        &mut self,
        document: DocumentId,
        levels: RestrictionPolicy,
        departures: RestrictionOverride,
    ) -> Option<Vec<Command>> {
        if !self.is_restoring() {
            return None;
        }
        // Alone, so that every event answering it is about it and about the file it may carry.
        if !self.first.is_empty() {
            return Some(vec![self.first.remove(0)]);
        }
        let mut commands = Vec::new();
        let now = levels.under(departures);
        let mut told = std::mem::take(&mut self.sent_at);
        let sent = match self.phase {
            Phase::Sending(sent) => sent,
            Phase::Placed => {
                self.the_last(&mut commands, true);
                return Some(commands);
            }
            Phase::LettingGo => {
                self.phase = Phase::LetGo;
                let (chosen, under) = std::mem::take(&mut self.letting_go);
                let seen = self.seen();
                if chosen != Chosen::Nothing || seen.is_some() {
                    commands.push(no_departures());
                }
                if chosen != Chosen::Nothing {
                    told.tell(meanwhile(under), &mut commands);
                    chosen.let_go(&mut commands);
                }
                if let Some(seen) = seen {
                    told.tell(meanwhile(now), &mut commands);
                    commands.extend(seen.shown());
                }
                if !commands.is_empty() {
                    commands.extend(restrict(levels, departures));
                }
                return Some(commands);
            }
            Phase::Together | Phase::Reopening | Phase::SendingTheLast | Phase::LetGo => {
                return None;
            }
        };
        let left = self.entries.get(sent..).unwrap_or_default();
        let on_disk = || Command::OnDisk { document };
        if left.is_empty() {
            if self.entries.is_empty() && self.written.is_some() {
                commands.push(on_disk());
            }
            if let Some(kept) = self.unanswered.first().filter(|kept| kept.is_placed()) {
                commands.push(no_departures());
                told.tell(meanwhile(kept.placed_under), &mut commands);
                kept.placed(&mut commands);
                commands.extend(restrict(levels, departures));
                self.phase = Phase::Placed;
            } else {
                self.the_last(&mut commands, false);
            }
            return Some(commands);
        }
        if sent == 0 {
            commands.push(no_departures());
        }
        let mut bytes = 0_usize;
        let together = left
            .iter()
            .take(AT_ONCE)
            .take_while(|kept| {
                bytes = bytes.saturating_add(kept.weight());
                bytes <= AT_ONCE_BYTES
            })
            .count()
            .max(1);
        for (at, kept) in (sent..).zip(left.iter().take(together)) {
            if self.written == Some(at) {
                commands.push(on_disk());
            }
            kept.done_again(&mut commands, &mut told);
        }
        if together == left.len() {
            if self.written == Some(self.entries.len()) {
                commands.push(on_disk());
            }
            if let Some(seen) = self.seen() {
                told.tell(meanwhile(now), &mut commands);
                commands.extend(seen.shown());
            }
            commands.extend(restrict(levels, departures));
            told = Told::default();
        }
        self.sent_at = told;
        self.phase = Phase::Sending(sent.saturating_add(together));
        Some(commands)
    }

    /// The exchange the dead worker did not answer, in `commands`, whose first edit's place the
    /// worker has where it is `placed`.
    fn the_last(&mut self, commands: &mut Vec<Command>, placed: bool) {
        self.phase = Phase::SendingTheLast;
        for (index, kept) in std::mem::take(&mut self.unanswered).into_iter().enumerate() {
            if placed && index == 0 {
                self.letting_go = (kept.chosen, kept.placed_under);
            }
            // At the reader's levels, for nobody has judged it. What is measured against something is
            // an exchange's only edit ([`together`]), so it is the first here and was placed.
            kept.acted(commands);
            self.out.acts.push(kept);
        }
        if !self.lets_go_apart() {
            commands.extend(self.seen().into_iter().flat_map(Seen::shown));
        }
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
        if matches!(
            self.phase,
            Phase::Sending(_) | Phase::Placed | Phase::LettingGo
        ) && !imports(&command)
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

/// Takes out of `queue` what waits there for the file that stood in `document`'s tab, another having
/// opened in its place: a command names the document in front or its own by a tab, and neither says
/// which file was meant (ADR 9993).
///
/// What is ahead of a tab brought to the front was given for the document the viewer has in front, which is
/// the one whose file has just been replaced. What waits behind a read keeps its file itself
/// (`viewer_host::in_order::Behind`).
pub fn take_what_waits_for_the_last_file(
    queue: &mut std::collections::VecDeque<Command>,
    document: DocumentId,
) -> Vec<Command> {
    let mut front = document;
    let mut gone = Vec::new();
    for command in std::mem::take(queue) {
        if let Command::Focus(next) = &command {
            front = *next;
        }
        let about = match &command {
            Command::Written { document, .. }
            | Command::OnDisk { document }
            | Command::SaveFreshCopy { document, .. }
            | Command::Respond { document, .. }
            | Command::Unanswered { document }
            | Command::PolicyCopy { document, .. }
            | Command::RevocationMaterial { document, .. } => *document,
            _ => front,
        };
        if about == document && Goes::AllButAnswers.takes(&command) {
            gone.push(command);
        } else {
            queue.push_back(command);
        }
    }
    gone
}

/// Whether `command` answers something the last worker asked, opens a file in it, or speaks of a
/// save it made, and so is nothing to a worker that replaces it: what is held of these goes with
/// the worker they were for. What a server answered is such an answer: the request was the last
/// worker's.
#[must_use]
pub fn is_for_the_last_worker(command: &Command) -> bool {
    matches!(
        command,
        Command::InAnswerTo { .. }
            | Command::Supply { .. }
            | Command::SupplyFor { .. }
            | Command::Open { .. }
            | Command::Answer { .. }
            | Command::AnswerScripts { .. }
            | Command::AnswerScript { .. }
            | Command::Respond { .. }
            | Command::Unanswered { .. }
            | Command::PolicyCopy { .. }
            | Command::RevocationMaterial { .. }
            | Command::Written { .. }
    )
}

/// The field whose value `edit` changes, where that is what it does.
#[must_use]
pub fn field_changed(edit: &Edit) -> Option<&QualifiedName> {
    // Every edit is named, so that one added to the vocabulary is placed here.
    match edit {
        Edit::SetField { field, .. }
        | Edit::Turn { field, .. }
        | Edit::ChooseFile { field, .. } => Some(field),
        Edit::Markup { .. }
        | Edit::Redact { .. }
        | Edit::DiscardRedactions
        | Edit::Pages { .. }
        | Edit::FreeText { .. }
        | Edit::SetFreeText { .. }
        | Edit::SetNoteText { .. }
        | Edit::Attach { .. }
        | Edit::Detach { .. }
        | Edit::SetInformation { .. }
        | Edit::TakeOutMetadata { .. }
        | Edit::Note { .. }
        | Edit::Reply { .. }
        | Edit::State { .. }
        | Edit::Comments { .. }
        | Edit::Delete { .. }
        | Edit::Move { .. }
        | Edit::Resize { .. } => None,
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
            | Command::BackTo(_)
            | Command::TakeOut(_)
            | Command::CommitField { .. }
            | Command::CancelField { .. }
    )
}

/// Whether `command` writes the document, or a copy of it, as a person's own act.
fn writes_the_document(command: &Command) -> bool {
    matches!(
        command.bare(),
        Command::Save | Command::SaveFreshCopy { .. } | Command::SaveRevocation
    )
}

/// Whether `command` was given for the document in the window, so that it says nothing of another:
/// it changes or writes that one, acts on what is at a place in it, or reports on it.
///
/// What moves the reader about, and a search, does no harm in another document and is not one. Nor
/// is the release of a button, which does nothing without its press and which the viewer has to be
/// told.
fn is_about_the_document(command: &Command) -> bool {
    is_a_change(command)
        || writes_the_document(command)
        || matches!(
            command.bare(),
            Command::Archive(_)
                | Command::Print(_)
                | Command::Extract { .. }
                | Command::OpenSignedRevision { .. }
                | Command::OpenEarlierState { .. }
                | Command::AsSigned(_)
                | Command::Written { .. }
                | Command::OnDisk { .. }
                | Command::Activate(_)
                | Command::SetGroup { .. }
                | Command::DrawPale(_)
                | Command::OpeningList { .. }
                | Command::OpenedList { .. }
                | Command::Select(_)
                | Command::Respond { .. }
                | Command::Unanswered { .. }
                | Command::PolicyCopy { .. }
                | Command::RevocationMaterial { .. }
                | Command::Report
                | Command::Presented
                | Command::Pointer {
                    action: PointerAction::Pressed,
                    ..
                }
        )
}

/// Why what waited was not done, where another document opened in the window in the meantime.
pub const ANOTHER_OPENED: &str =
    "another document opened in this window before the confined viewer came to them";

/// Why what waited was not done, where the window takes no more commands.
pub const WINDOW_STOPPED: &str = "this window has stopped";

/// What a window says of commands that `waited` in it and are not carried out, and `why`: `None`
/// where there was none a person would miss (ADR 9993).
#[must_use]
pub fn not_done(waited: &[Command], why: &str) -> Option<String> {
    let mut names = Names::default();
    for command in waited {
        names.waited(command);
    }
    names
        .list()
        .map(|names| format!("these were not done, because {why}: {names}"))
}

/// Whether `event`, answering a press, says that the viewer did not make it: it asks first, or
/// passes the press over because another question waits (ADR 4177).
fn holds_the_press(event: &Event) -> bool {
    match event {
        Event::Asking { operation, .. } => *operation == Operation::ChangeReadOnly,
        Event::Reported { notes, .. } => notes.iter().any(|note| {
            note.contains(ONE_QUESTION_AT_A_TIME) && note.to_lowercase().contains(A_READ_ONLY_PRESS)
        }),
        _ => false,
    }
}

/// The reader's levels and what the document departs from them in, told to a worker.
const fn restrict(levels: RestrictionPolicy, departures: RestrictionOverride) -> [Command; 2] {
    [
        Command::Restrict(RestrictionScope::Window(levels)),
        Command::Restrict(RestrictionScope::Document(departures)),
    ]
}

/// The document follows the levels told while the list is sent, whatever it departs from them in.
const fn no_departures() -> Command {
    Command::Restrict(RestrictionScope::Document(RestrictionOverride::NONE))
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
        RestrictionPolicy, RestrictionScope, SaveNumber, Selection, Viewing, Zoom,
    };

    use super::{
        ARRIVED, Goes, KeptEdits, MOST_BYTES, RESTORED, RESTORING, SAVE_UNANSWERED, Shown, Stopped,
        take_what_waits_for_the_last_file, together,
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
            turned: None,
            zoom: Zoom::FitPage,
            scroll: (0.0, 0.0),
        }
    }

    fn saved(number: u64) -> Event {
        Event::Saved {
            document: DOCUMENT,
            save: SaveNumber::new(number),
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
        assert_eq!(kept.handed_again(true, |_| Vec::new()).said, None);
        let _ = kept.opened(Shown::ItsOwn);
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

    /// **A button turned is sent again as its value alone**: what its action did once is not done a
    /// second time for a worker that died (ADR 10147). One a reader's level refused is not sent.
    #[test]
    fn a_turned_button_is_sent_again_as_its_value() {
        let turned = |on: &str| {
            Command::Edit(Edit::Turn {
                widget: ObjectId::new(5, 0),
                field: QualifiedName::root("box"),
                value: Entered::Text(on.to_owned()),
                at: None,
            })
        };
        let mut kept = KeptEdits::default();
        exchange(&mut kept, turned("Yes"), &[]);
        let (sent, said) = sent_again(&mut kept);
        assert_eq!(sent, texts(&[filled("box", "Yes")]));
        assert_eq!(said.as_deref(), Some(RESTORED));

        let mut kept = KeptEdits::default();
        exchange(&mut kept, turned("Yes"), &[asking(1)]);
        exchange(&mut kept, answer(true, 1), &[]);
        let (sent, _) = sent_again(&mut kept);
        assert_eq!(sent, texts(&[filled("box", "Yes")]), "allowed");

        let mut kept = KeptEdits::default();
        exchange(&mut kept, turned("Yes"), &[asking(1)]);
        exchange(&mut kept, answer(false, 1), &[]);
        assert!(kept.worker_died().said.is_empty(), "nothing was done");

        // What the box's action asks or is refused in the same exchange is not about its value:
        // here a clip handed over (ADR 10167).
        let about_a_clip = Event::Refused {
            document: DOCUMENT,
            operation: Operation::HandOverMedia,
            notes: Vec::new(),
        };
        for event in [
            Event::Asking {
                document: DOCUMENT,
                operation: Operation::HandOverMedia,
                notes: Vec::new(),
                number: QuestionNumber::new(2),
            },
            about_a_clip,
        ] {
            let mut kept = KeptEdits::default();
            exchange(&mut kept, turned("Yes"), &[event]);
            exchange(&mut kept, answer(false, 2), &[]);
            let (sent, _) = sent_again(&mut kept);
            assert_eq!(sent, texts(&[filled("box", "Yes")]));
        }
    }

    /// **An undo that crossed no edit of the person's is not sent again** (ADR 10167), and is the
    /// last command of its exchange, whose answer says so of it.
    #[test]
    fn an_undo_that_crossed_no_edit_is_not_sent_again() {
        let mut kept = KeptEdits::default();
        exchange(&mut kept, filled("a", "1"), &[]);
        exchange(&mut kept, committed("a"), &[]);
        for step in [Command::Undo, Command::Redo] {
            exchange(
                &mut kept,
                step,
                &[Event::PassedNoEdit { document: DOCUMENT }],
            );
        }
        exchange(&mut kept, Command::Undo, &[]);
        let (sent, _) = sent_again(&mut kept);
        assert_eq!(
            sent,
            texts(&[filled("a", "1"), committed("a"), Command::Undo])
        );
        assert_eq!(together(&[Command::Undo, Command::Undo, Command::Redo]), 1);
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
        let _ = kept.opened(Shown::ItsOwn);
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
                document(RestrictionOverride::NONE),
                window(RestrictionPolicy::uniform(RestrictionLevel::Off)),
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

    /// **A close asks about what the person did though the worker calls the document clean**: a
    /// value filled, one filled again behind a save, and one behind an undo of the saved one. It asks
    /// nothing where the file holds the state that stands, undone back to included.
    #[test]
    fn a_change_the_worker_denies_is_still_counted() {
        let mut kept = KeptEdits::default();
        assert!(!kept.a_change_is_unwritten(), "control");
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        assert_eq!(kept.told(false), Some(false), "the worker's word");
        assert!(kept.a_change_is_unwritten());

        let _ = exchange(&mut kept, Command::Save, &[saved(1)]);
        assert!(kept.a_change_is_unwritten(), "not on the disk yet");
        kept.saved(SaveNumber::new(1));
        assert!(!kept.a_change_is_unwritten());

        let _ = exchange(&mut kept, filled("a", "12"), &[]);
        let _ = exchange(&mut kept, filled("a", "123"), &[]);
        let _ = exchange(&mut kept, Command::Undo, &[]);
        assert!(
            kept.a_change_is_unwritten(),
            "what nothing has ended is undone a value at a time"
        );
        let _ = exchange(&mut kept, Command::Redo, &[]);
        let commit = Command::CommitField {
            field: QualifiedName::root("a"),
            by: Committing::Unstated,
        };
        let _ = exchange(&mut kept, commit, &[]);
        let _ = exchange(&mut kept, Command::Undo, &[]);
        assert!(
            !kept.a_change_is_unwritten(),
            "one field's typing is one step once it is committed"
        );
        let _ = exchange(&mut kept, Command::Redo, &[]);
        assert!(kept.a_change_is_unwritten());
        let _ = exchange(&mut kept, Command::Undo, &[]);
        let _ = exchange(&mut kept, Command::Undo, &[]);
        assert!(
            kept.a_change_is_unwritten(),
            "the file holds what was undone"
        );
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        assert!(
            kept.a_change_is_unwritten(),
            "another step in the same place"
        );
    }

    /// Going back over several steps leaves the count at a state no file holds, and so does every undo
    /// and redo from there, until the next save.
    #[test]
    fn a_leap_back_over_a_save_is_a_change() {
        let mut kept = KeptEdits::default();
        for value in ["a", "b", "c"] {
            let _ = exchange(&mut kept, filled(value, "1"), &[]);
        }
        let _ = exchange(&mut kept, Command::Save, &[saved(1)]);
        kept.saved(SaveNumber::new(1));
        let at = viewer_core::Moment { edits: 1, acts: 0 };
        let _ = exchange(&mut kept, Command::BackTo(at), &[]);
        assert!(kept.a_change_is_unwritten());
        let _ = exchange(&mut kept, Command::Undo, &[]);
        assert!(
            kept.a_change_is_unwritten(),
            "the saved state is not beneath"
        );
        let _ = exchange(&mut kept, Command::Save, &[saved(2)]);
        kept.saved(SaveNumber::new(2));
        assert!(!kept.a_change_is_unwritten());
        let _ = exchange(&mut kept, Command::TakeOut(at), &[]);
        assert!(kept.a_change_is_unwritten());
    }

    /// An undo the worker says crossed nothing takes no edit out of the count, and what is no longer
    /// kept for another worker is counted on.
    #[test]
    fn what_ends_the_keeping_does_not_end_the_count() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let passed = Event::PassedNoEdit { document: DOCUMENT };
        let _ = exchange(&mut kept, Command::Undo, &[passed]);
        assert!(kept.a_change_is_unwritten());

        let import = Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(b"%FDF-1.2".to_vec()),
        };
        let _ = exchange(&mut kept, import, &[]);
        assert!(kept.stopped.is_some(), "the list ends with an import");
        let _ = exchange(&mut kept, Command::Save, &[saved(1)]);
        kept.saved(SaveNumber::new(1));
        assert!(!kept.a_change_is_unwritten());
        let _ = exchange(&mut kept, filled("a", "2"), &[]);
        assert!(kept.a_change_is_unwritten());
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
        let _ = kept.opened(Shown::ItsOwn);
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
        let _ = exchange(&mut kept, Command::Save, &[saved(1)]);
        kept.saved(SaveNumber::new(1));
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
            let _ = exchange(&mut kept, Command::Save, &[saved(1)]);
            if reached {
                kept.saved(SaveNumber::new(1));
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

    /// **Each of two saves in flight has a place of its own** (ADR 10548): the new worker is told of
    /// the newest whose bytes reached the disk, whichever word came last, and a number the worker
    /// made up or gave twice counts nothing the file does not hold.
    #[test]
    fn a_new_worker_is_told_of_the_newest_save_that_reached_the_disk() {
        // The numbers the two saves answer with, those the window says are on the disk, and how
        // many edits stand ahead of the word to the new worker.
        for (numbers, reached, ahead) in [
            ([1, 2], &[1][..], Some(1)),
            ([1, 2], &[2], Some(2)),
            ([1, 2], &[1, 2], Some(2)),
            ([1, 2], &[2, 1], Some(2)),
            ([1, 2], &[3], None),
            ([1, 2], &[], None),
            ([7, 7], &[7], Some(1)),
            ([7, 7], &[7, 7], Some(1)),
        ] {
            let mut kept = KeptEdits::default();
            for (edit, number) in ["1", "2"].into_iter().zip(numbers) {
                let _ = exchange(&mut kept, filled("a", edit), &[]);
                let _ = exchange(&mut kept, Command::Save, &[saved(number)]);
            }
            for number in reached {
                kept.saved(SaveNumber::new(*number));
            }
            let (sent, _) = sent_again(&mut kept);
            let told = sent.iter().position(|command| command.contains("OnDisk"));
            let edits = told.map(|at| {
                sent[..at]
                    .iter()
                    .filter(|command| command.contains("SetField"))
                    .count()
            });
            assert_eq!(edits, ahead, "{numbers:?} {reached:?}: {sent:?}");
        }
    }

    /// The first save of a worker that replaced another has the number the dead one's first had, and
    /// a word that comes late is about bytes this list no longer places.
    #[test]
    fn a_dead_workers_save_is_not_taken_for_the_new_ones() {
        let mut kept = KeptEdits::default();
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let _ = exchange(&mut kept, Command::Save, &[saved(1)]);
        let _ = sent_again(&mut kept);
        kept.saved(SaveNumber::new(1));
        assert_eq!(kept.written, None);
    }

    /// **What waited in the window goes the way of the list** (ADR 9938): a change is taken out of
    /// the queue and named where the file changed or a second death gave the list up, and stays
    /// where the list is sent again.
    #[test]
    fn a_waiting_edit_is_not_sent_where_the_list_is_given_up() {
        let waiting = |_| vec![Command::Undo, filled("b", "2")];
        let died = || {
            let mut kept = KeptEdits::default();
            let _ = exchange(&mut kept, filled("a", "1"), &[]);
            let _ = kept.worker_died();
            kept
        };
        let mut kept = died();
        let handed = kept.handed_again(true, |goes| {
            assert_eq!(goes, Goes::Answers, "no change is taken");
            Vec::new()
        });
        assert_eq!((handed.said, handed.lost, handed.same), (None, false, true));
        let handed = died().handed_again(false, waiting);
        assert!(handed.lost && !handed.same);
        let said = handed.said.expect("both are named");
        assert!(
            said.contains("field a") && said.contains("field b"),
            "{said}"
        );

        let _ = kept.opened(Shown::ItsOwn);
        assert!(kept.worker_died().lost);
        let said = kept.handed_again(true, waiting).said.expect("it is named");
        assert!(
            said.contains("second time") && said.contains("field b"),
            "{said}"
        );
        assert!(!said.contains("field a"), "already said: {said}");

        // Nothing was kept, and still the waiting edit was made in another file.
        let mut kept = KeptEdits::default();
        let _ = kept.worker_died();
        let said = kept.handed_again(false, waiting).said.expect("it is named");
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
        let _ = kept.opened(Shown::ItsOwn);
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
        let _ = kept.opened(Shown::ItsOwn);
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
        let _ = kept.opened(Shown::ItsOwn);
        let _ = kept.next_exchange(
            DOCUMENT,
            RestrictionPolicy::default(),
            RestrictionOverride::NONE,
        );
        let death = kept.worker_died();
        assert!(death.lost);
        assert!(death.said[0].contains("the field name"), "{death:?}");
        let _ = kept.opened(Shown::ItsOwn);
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
        let said = kept.handed_again(false, |_| Vec::new()).said.expect("said");
        assert!(
            said.contains("changed") && said.contains("the field a"),
            "{said}"
        );
        assert!(kept.scripts_answered_again(DOCUMENT).is_none());
        let _ = kept.opened(Shown::ItsOwn);
        assert!(!kept.is_restoring());

        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let _ = kept.opened(Shown::Another);
        assert!(kept.worker_died().lost, "nothing to send");
    }

    /// **What a file asks for as it opens again was asked for before, and what a file that has
    /// changed on the disk asks for was not** (ISO 32000-2 §12.6.4, ADR 10064).
    #[test]
    fn only_the_same_file_has_asked_before() {
        let opening = [
            Event::Opened {
                document: DOCUMENT,
                pages: 1,
            },
            Event::OpenUri {
                document: DOCUMENT,
                uri: "https://example.org/".to_owned(),
            },
        ];
        let [_, link] = &opening;
        for same in [true, false] {
            let mut kept = KeptEdits::default();
            let _ = kept.answered(&opening, None);
            assert!(!kept.withholds(link), "the first time");
            let _ = kept.opened(Shown::ItsOwn);
            let _ = kept.worker_died();
            assert_eq!(kept.handed_again(same, |_| Vec::new()).same, same);
            // A second worker that ends before the file is open leaves the question where it was.
            let _ = kept.worker_died();
            let _ = kept.handed_again(true, |_| Vec::new());
            let _ = kept.answered(&opening, None);
            assert_eq!(kept.withholds(link), same, "the same file: {same}");
        }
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

    /// **A place given while a page was being read is one of the view the worker placed it in**: the page
    /// arrived before the exchange did, and its destination moved the view.
    #[test]
    fn a_point_out_as_the_view_moved_is_sent_with_the_view_it_was_placed_in() {
        let mut kept = KeptEdits::default();
        let resize = Command::Resize {
            width: 300,
            height: 100,
            scale: 1.0,
        };
        let _ = exchange(&mut kept, resize, &[]);
        kept.looked(page(2));
        kept.sending(&[Command::Edit(Edit::Note {
            at: (5.0, 5.0),
            text: "n".to_owned(),
        })]);
        kept.moved_meanwhile(page(4));
        kept.looked(page(4));
        let _ = kept.answered(&[], None);
        let (sent, _) = sent_again(&mut kept);
        assert!(sent[1].contains("page: 4"), "{sent:?}");
        assert!(sent[2].contains("Note"), "{sent:?}");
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
        let _ = kept.opened(Shown::ItsOwn);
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

    /// **What waits goes with what it was given for** (ADR 9993): an answer with the worker that
    /// asked, a change and a save with the edits they rest on, and all that names a place in the
    /// document with the document. What moves the reader stays.
    #[test]
    fn what_waits_goes_with_what_it_was_given_for() {
        let every = [
            Goes::Answers,
            Goes::Changes,
            Goes::Everything,
            Goes::AllButAnswers,
        ];
        let arrived = || Command::Respond {
            document: DOCUMENT,
            answers: viewer_core::Answered::Submission,
            source: "https://example.com/form".to_owned(),
            format: pdf_model::action::DataFormat::Fdf,
            bytes: Vec::new(),
        };
        let press = Command::Pointer {
            at: (1.0, 1.0),
            action: PointerAction::Pressed,
        };
        for (command, goes) in [
            (answer(true, 1), [true, true, true, false]),
            (arrived(), [true; 4]),
            (filled("a", "1"), [false, true, true, true]),
            (Command::Save, [false, true, true, true]),
            (press, [false, false, true, true]),
            (Command::Copy, [false; 4]),
            (Command::View(page(1)), [false; 4]),
        ] {
            assert_eq!(
                every.map(|which| which.takes(&command)),
                goes,
                "{command:?}"
            );
        }

        // A server's answer that waited is named, with the list and without one.
        let mut kept = KeptEdits::default();
        let _ = kept.worker_died();
        let handed = kept.handed_again(true, |_| vec![arrived()]);
        assert!(!handed.lost, "no edit was");
        assert!(handed.said.is_some_and(|said| said.contains(ARRIVED)));
        let _ = exchange(&mut kept, filled("a", "1"), &[]);
        let _ = kept.worker_died();
        let handed = kept.handed_again(true, |_| vec![arrived()]);
        assert_eq!(handed.said, None, "said behind the list");
        assert_eq!(kept.untold.said, [ARRIVED]);
    }

    /// A dead worker's save is nothing to the one that replaces it, so the word that it is on disk goes
    /// with the worker (review 3419's C02): the list tells the new one of that file by `OnDisk`.
    #[test]
    fn the_word_for_a_dead_workers_save_goes_with_the_worker() {
        for goes in [Goes::Answers, Goes::Changes, Goes::Everything] {
            assert!(
                goes.takes(&Command::Written {
                    document: DOCUMENT,
                    save: SaveNumber::new(1),
                }),
                "{goes:?}"
            );
        }
    }

    /// **What waits for a file is not done to the one that opened in its tab** (ADR 9993), and what
    /// waits for another tab is that tab's.
    #[test]
    fn what_waits_for_a_file_is_not_done_to_the_next_in_its_tab() {
        let other = DocumentId(7);
        let mut queue = std::collections::VecDeque::from([
            filled("a", "1"),
            Command::Copy,
            Command::Written {
                document: other,
                save: SaveNumber::new(1),
            },
            Command::Focus(other),
            filled("b", "2"),
            Command::Unanswered { document: DOCUMENT },
        ]);
        let gone = take_what_waits_for_the_last_file(&mut queue, DOCUMENT);
        assert_eq!(
            texts(&gone),
            texts(&[filled("a", "1"), Command::Unanswered { document: DOCUMENT }])
        );
        assert_eq!(queue.len(), 4, "{queue:?}");

        let mut queue = std::collections::VecDeque::from([filled("a", "1")]);
        assert_eq!(
            take_what_waits_for_the_last_file(&mut queue, DOCUMENT).len(),
            1
        );
    }

    /// **A restart over an embedded document goes back to where the reader was in the file around
    /// it**, and to the last view seen for any other (ADR 9993).
    #[test]
    fn a_restart_over_an_embedded_document_goes_back_to_the_view_around_it() {
        let mut kept = KeptEdits::default();
        let _ = kept.opened(Shown::ItsOwn);
        kept.looked(page(3));
        let before = kept.standing();
        let _ = kept.worker_died();
        let handed = kept.handed_again(true, |_| Vec::new());
        assert_eq!((handed.view, handed.same), (None, true));
        assert_eq!(kept.standing(), before);
        let _ = kept.answered(&[], None);
        let _ = kept.opened(Shown::ItsOwn);

        let _ = kept.answered(&[], None);
        assert!(kept.opened(Shown::Embedded));
        assert_ne!(kept.standing(), before);
        kept.looked(page(9));
        let _ = kept.worker_died();
        let handed = kept.handed_again(true, |_| Vec::new());
        assert_eq!((handed.view, handed.same), (Some(page(3)), false));
    }
}

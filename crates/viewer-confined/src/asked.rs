//! What the person asked a confined viewer for, held against what it answers (ADR 10442).
//!
//! A worker is untrusted, and some of its events do something outside the window: text goes to the
//! clipboard, a file is written, a conversion or a print is begun. Each of those is the answer to one
//! command, so it is believed only in the answer to that command, and once. What was not asked for is
//! taken out of the answer and said; no window sees it, whichever window it is.
//!
//! | event | taken in the answer to | how often |
//! |---|---|---|
//! | `Copied` | `Copy` | once |
//! | `Saved`, `Appended`, `FreshCopyOffered` | `Save`, `SaveRevocation` | one of the three, once |
//! | `FreshCopy` | `SaveFreshCopy` | once |
//! | `Extracted`, a person's | `Extract` | the file and the files related to it, [`MOST_FILES`] |
//! | `Extracted`, a fragment's | an `Open` that carried a fragment | one document, and files beside it |
//! | `Archiving` | an `Archive` of the same target and profile | once |
//! | `Printing` | `Print(Start)` | once |
//!
//! Two answers come later than the command, and the claim waits with them. A question at the reader's
//! *ask* level takes it: the yes to that question releases it, and a no ends it, but for the two
//! questions of a print that is made either way. An embedded file whose key the document opened
//! without takes it as well: the `Open` that brings the key releases it (ISO 32000-2 §7.6.6).
//!
//! **A claim ends with the document it was made in**: with its close, with another in its place, and
//! with the worker, which this is a part of. A worker numbers its own questions, so one whose number
//! was given out before takes the claims of the earlier with it.
//!
//! **Everything else passes**, for one of two reasons, and [`Claim::of`] names each event under its
//! own. It changes only what this window shows. Or it is the document's to raise at any moment, by a
//! script, a timer or a page's own action: a link, a form to send, a file to read, a clip to play. A
//! worker that raises one unasked has no more than a hostile document has, and the reader's level for
//! each is what stands in front of both.
//!
//! **The level for scripts is held here** (ADR 10554), because what a script does reaches the window as
//! an event and the window's side of a script is this crate's: at `off` nobody's script beeps, uses the
//! console or puts up a box to type into ([`Scripts::forbid`]).

use std::collections::{BTreeMap, VecDeque};

use pdf_model::restriction::Operation;
use pdf_syntax::FileBytes;
use viewer_core::{
    Archiving, Command, DocumentId, Event, Extraction, Printing, QuestionNumber, ScriptQuestion,
    Scripting,
};

/// The most files one extraction is answered with: the file, and those ISO 32000-2 §7.11.4.2 relates
/// to it. The clause states no number and its own example is a set of five; this is a choice far past
/// any such set, and the answer's bytes have the frame's own bound.
const MOST_FILES: usize = 1024;

/// The most questions a claim is kept behind; past it the oldest is let go, and its yes releases
/// nothing. A window shows one question at a time, so an honest worker comes nowhere near.
const MOST_QUESTIONS: usize = 64;

/// One thing outside the window that a person asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Claim {
    /// Text for the clipboard.
    Copy,
    /// The document written, or the offer of a copy in place of that.
    Save,
    /// The whole copy offered in place of a save.
    WholeCopy,
    /// An embedded file, taken out by a person.
    File,
    /// The embedded file a fragment names (Annex O's `ef`).
    FileOfTheFragment {
        /// How long the fragment is, in bytes. What follows `ef` in it goes with the file, so the file's
        /// is shorter, and a chain of documents that each open the next comes to an end.
        length: usize,
    },
    /// A conversion to this target under this profile.
    Conversion(Archiving),
    /// A print job.
    Print,
}

impl Claim {
    /// What `event` has to be asked for as, and how a sentence names it, or `None` for an event that
    /// is taken whenever it comes.
    ///
    /// Without a catch-all arm, so that an event added to the core stops this crate's build until it
    /// is said here which of the two it is.
    fn of(event: &Event) -> Option<(Self, &'static str)> {
        Some(match event {
            Event::Copied { .. } => (Self::Copy, "text for the clipboard"),
            Event::Saved { .. } | Event::Appended { .. } => (Self::Save, "a saved document"),
            Event::FreshCopyOffered { .. } => (Self::Save, "an offer to write a whole copy"),
            Event::FreshCopy { .. } => (Self::WholeCopy, "a copy of the document"),
            Event::Archiving { asked, .. } => {
                (Self::Conversion(asked.clone()), "a grant to convert")
            }
            Event::Printing { .. } => (Self::Print, "a grant to print"),
            Event::Extracted { asked, .. } => match asked {
                Extraction::Asked => (Self::File, "an embedded file"),
                Extraction::Fragment => (
                    Self::FileOfTheFragment {
                        length: usize::MAX,
                    },
                    "an embedded file to open",
                ),
                // Offered by name and written nowhere.
                Extraction::Activated => return None,
            },
            // The document's to raise: the reader's level stands in front of each.
            Event::OpenUri { .. }
            | Event::Submit { .. }
            | Event::NeedsFile { .. }
            | Event::SignaturePoliciesPublished { .. }
            | Event::Media { .. }
            | Event::OperateMedia { .. }
            | Event::Beep { .. }
            | Event::Console { .. }
            | Event::Asking { .. }
            | Event::AskingToRunScripts { .. }
            | Event::ScriptAsking { .. }
            | Event::ScriptQuestionWithdrawn { .. }
            // What the window shows, and nothing past it.
            | Event::PasswordRequired { .. }
            | Event::RecipientRequired { .. }
            | Event::Opened { .. }
            | Event::OpenFailed { .. }
            | Event::Closed(_)
            | Event::PageChanged { .. }
            | Event::NeedsRender(_)
            | Event::Damage(_)
            | Event::Transition { .. }
            | Event::Dirty { .. }
            | Event::PassedNoEdit { .. }
            | Event::Poster { .. }
            | Event::Refused { .. }
            | Event::Warned { .. }
            | Event::ListOpens { .. }
            | Event::AttachmentsChanged { .. }
            | Event::LayersChanged { .. }
            | Event::Reported { .. }
            | Event::Searched { .. } => return None,
        })
    }

    /// Whether `event`, which has to be asked for as `wanted`, is answered for by this claim, where
    /// `taken` events were already.
    fn answers_for(&self, wanted: &Self, event: &Event, taken: usize) -> bool {
        match self {
            Self::File => *wanted == Self::File && taken < MOST_FILES,
            Self::FileOfTheFragment { length } => {
                let Event::Extracted {
                    asked: Extraction::Fragment,
                    bytes,
                    fragment,
                    ..
                } = event
                else {
                    return false;
                };
                // ISO 32000-2 Annex O, Table Annex O.3's `ef` opens "the embedded file". Those
                // §7.11.4.2 relates to it may come with it, as files: §7.5.2's header is what every
                // window opens one as a document by (`viewer_host::opens_as_document`).
                taken < MOST_FILES
                    && (taken == 0 || !bytes.starts_with(b"%PDF-"))
                    && fragment.as_ref().is_none_or(|rest| rest.len() < *length)
            }
            Self::Copy | Self::Save | Self::WholeCopy | Self::Conversion(_) | Self::Print => {
                self == wanted && taken == 0
            }
        }
    }

    /// Whether it is for a file, which may wait for the document's key.
    const fn is_a_file(&self) -> bool {
        matches!(self, Self::File | Self::FileOfTheFragment { .. })
    }

    /// Whether it outlives a no to a question about `operation`: a print whose fidelity or whose
    /// scaling was asked about is made after either answer.
    fn survives_a_no(&self, operation: Operation) -> bool {
        *self == Self::Print
            && matches!(
                operation,
                Operation::PrintFaithfully | Operation::OverridePreference
            )
    }
}

/// A question the claims of a command wait behind.
#[derive(Debug)]
struct Behind {
    question: QuestionNumber,
    document: DocumentId,
    operation: Operation,
    claims: Vec<Claim>,
}

/// What was asked of one worker and is not answered yet.
#[derive(Debug, Default)]
pub(crate) struct Asked {
    /// The claims waiting behind a question, oldest first.
    questions: VecDeque<Behind>,
    /// The files waiting for the document's key.
    for_a_key: Vec<Claim>,
    /// Whether a key was asked for and no `Open` has brought one.
    key_wanted: bool,
    /// Whether the scripts of the worker's documents run, by the level this window sent.
    scripts: Scripts,
    /// The file last sent to be opened, which an `Open` that brings a key sends again.
    sent: Option<FileBytes>,
}

/// What the reader's level for scripts, and the person where it asks, let a document's scripts do.
///
/// **Held here and not left to the worker**: a level is the reader's only where a worker that was taken
/// over cannot raise what the level forbids (`CLAUDE.md`, *A document's restrictions are the reader's to
/// set*). At `off`, the default, no runner of this window's runs, so no beep, no console and no box to
/// type into can be a script's.
#[derive(Debug, Clone, Copy, Default)]
struct Scripts {
    /// Whether the level runs them without asking.
    on: bool,
    /// Whether the level asks first.
    ask: bool,
    /// Whether the person said yes to one of this worker's documents, which stands while the level
    /// asks and whenever it does again, as the worker's viewer keeps it.
    yes: bool,
}

impl Scripts {
    /// How a sentence names `event` where it is a script's and no script runs, or a question that this
    /// level does not ask. An alert passes at every level, because an XFA form's own validation notice
    /// is one and needs no script (XFA 3.3 page 642); it is titled with the document that shows it and
    /// answered with a button.
    fn forbid(self, event: &Event) -> Option<&'static str> {
        let run = self.on || (self.ask && self.yes);
        match event {
            Event::Beep { .. } if !run => Some("a script's beep"),
            Event::Console { .. } if !run => Some("a script's console request"),
            Event::ScriptAsking {
                question: ScriptQuestion::Response { .. },
                ..
            } if !run => Some("a script's question to type an answer to"),
            Event::AskingToRunScripts { .. } if !self.ask => {
                Some("a question whether scripts may run")
            }
            _ => None,
        }
    }
}

impl Asked {
    /// `events`, the worker's answer to `command`, without what `command` did not ask for, and with a
    /// sentence at the end that says what was left out.
    pub(crate) fn admit(&mut self, command: &Command, events: Vec<Event>) -> Vec<Event> {
        let claims = self.claims_of(command);
        self.admit_for(claims, events)
    }

    /// `events` that answer no command, with the same left out.
    pub(crate) fn admit_unprompted(&mut self, events: Vec<Event>) -> Vec<Event> {
        self.admit_for(Vec::new(), events)
    }

    /// `events` as far as `claims` go, and the claims nothing answered kept where a question or a key
    /// is what they wait for.
    fn admit_for(&mut self, claims: Vec<Claim>, events: Vec<Event>) -> Vec<Event> {
        let mut claims: Vec<(Claim, usize)> = claims.into_iter().map(|claim| (claim, 0)).collect();
        let mut unasked: BTreeMap<&'static str, usize> = BTreeMap::new();
        let mut about = None;
        let mut admitted = Vec::with_capacity(events.len());
        for event in events {
            if let Some(named) = self.scripts.forbid(&event) {
                let count = unasked.entry(named).or_default();
                *count = count.saturating_add(1);
                about = about.or_else(|| document_of(&event));
                continue;
            }
            let Some((wanted, named)) = Claim::of(&event) else {
                self.follow(&event);
                admitted.push(event);
                continue;
            };
            let claim = claims
                .iter_mut()
                .find(|(claim, taken)| claim.answers_for(&wanted, &event, *taken));
            if let Some((_, taken)) = claim {
                *taken = taken.saturating_add(1);
                admitted.push(event);
            } else {
                let count = unasked.entry(named).or_default();
                *count = count.saturating_add(1);
                about = about.or_else(|| document_of(&event));
            }
        }
        let left = claims
            .into_iter()
            .filter(|(_, taken)| *taken == 0)
            .map(|(claim, _)| claim)
            .collect();
        self.keep(left, &admitted);
        if let Some(document) = about {
            admitted.push(Event::Reported {
                document,
                page: None,
                notes: unasked
                    .into_iter()
                    .map(|(named, count)| not_asked_for(named, count))
                    .collect(),
            });
        }
        admitted
    }

    /// What `command` asks for outside the window. The answer to a question asks for what the
    /// question held back.
    fn claims_of(&mut self, command: &Command) -> Vec<Claim> {
        let question = match command {
            Command::InAnswerTo { question, .. } => Some(*question),
            _ => None,
        };
        match command.bare() {
            Command::Answer { proceed, .. } => self.released(question, *proceed),
            Command::Scripts(scripting) => {
                self.scripts.on = matches!(scripting, Scripting::Run(_));
                self.scripts.ask = matches!(scripting, Scripting::Ask(_));
                Vec::new()
            }
            Command::AnswerScripts { proceed: true, .. }
            | Command::Reopened {
                scripts: Some(true),
                ..
            } => {
                self.scripts.yes = true;
                Vec::new()
            }
            Command::Copy => vec![Claim::Copy],
            Command::Save | Command::SaveRevocation => vec![Claim::Save],
            Command::SaveFreshCopy { .. } => vec![Claim::WholeCopy],
            Command::Extract { .. } => vec![Claim::File],
            Command::Archive(asked) => vec![Claim::Conversion(asked.clone())],
            Command::Print(Printing::Start(_)) => vec![Claim::Print],
            Command::Open {
                bytes, fragment, ..
            } => {
                self.key_wanted = false;
                let mut claims = std::mem::take(&mut self.for_a_key);
                // A key is brought with the file it is for; any other is another document.
                if !claims.is_empty()
                    && !self
                        .sent
                        .as_ref()
                        .is_some_and(|sent| same_file(sent, bytes))
                {
                    claims.clear();
                }
                self.sent = Some(bytes.clone());
                // One file arrives at a time, so a question about processing an earlier is over.
                self.questions
                    .retain(|behind| behind.operation != Operation::Process);
                if let Some(fragment) = fragment {
                    claims.retain(|claim| !matches!(claim, Claim::FileOfTheFragment { .. }));
                    claims.push(Claim::FileOfTheFragment {
                        length: fragment.len(),
                    });
                }
                claims
            }
            Command::Close(document) => {
                self.gone(*document, true);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// What `event` says of the document the claims were made in: another in its place, or none.
    fn follow(&mut self, event: &Event) {
        match event {
            Event::Opened { document, .. } => self.gone(*document, false),
            Event::Closed(document) => self.gone(*document, true),
            _ => {}
        }
    }

    /// Lets go of what was asked in `document`. A question about processing is another file's, which
    /// has not opened, so it goes only where `arriving` says that one has gone too.
    fn gone(&mut self, document: DocumentId, arriving: bool) {
        self.questions.retain(|behind| {
            behind.document != document || (!arriving && behind.operation == Operation::Process)
        });
        self.for_a_key.clear();
        self.key_wanted = false;
    }

    /// The claims behind `question`, answered with `proceed`; behind the oldest where the answer names
    /// none, which is the one the core takes such an answer for.
    fn released(&mut self, question: Option<QuestionNumber>, proceed: bool) -> Vec<Claim> {
        let at = match question {
            Some(number) => self
                .questions
                .iter()
                .position(|behind| behind.question == number),
            None => Some(0),
        };
        let Some(behind) = at.and_then(|at| self.questions.remove(at)) else {
            return Vec::new();
        };
        let operation = behind.operation;
        behind
            .claims
            .into_iter()
            .filter(|claim| proceed || claim.survives_a_no(operation))
            .collect()
    }

    /// Keeps the claims `left` by an answer whose events were `events`: behind the question it asked,
    /// or until the key it asked for. With neither, the command was refused or found nothing, and
    /// nothing is owed for it.
    fn keep(&mut self, left: Vec<Claim>, events: &[Event]) {
        self.key_wanted |= events.iter().any(|event| {
            matches!(
                event,
                Event::PasswordRequired { .. } | Event::RecipientRequired { .. }
            )
        });
        let mut asking = None;
        for event in events {
            if let Event::Asking {
                document,
                number,
                operation,
                ..
            } = event
            {
                self.questions.retain(|behind| behind.question != *number);
                asking = asking.or(Some((*document, *number, *operation)));
            }
        }
        if left.is_empty() {
            return;
        }
        if let Some((document, question, operation)) = asking {
            if self.questions.len() >= MOST_QUESTIONS {
                self.questions.pop_front();
            }
            self.questions.push_back(Behind {
                question,
                document,
                operation,
                claims: left,
            });
        } else if self.key_wanted {
            // One prompt serves every file reached before it is answered.
            for claim in left {
                if claim.is_a_file() && !self.for_a_key.contains(&claim) {
                    self.for_a_key.push(claim);
                }
            }
        }
    }
}

/// Whether the two are one file, read where they are not one handle on it.
fn same_file(this: &FileBytes, that: &FileBytes) -> bool {
    this.same(that)
        || (this.len() == that.len() && this.read(0..this.len()) == that.read(0..that.len()))
}

/// The document an event [`Claim::of`] names is about.
const fn document_of(event: &Event) -> Option<viewer_core::DocumentId> {
    match event {
        Event::Copied { document, .. }
        | Event::Saved { document, .. }
        | Event::Appended { document, .. }
        | Event::FreshCopyOffered { document, .. }
        | Event::FreshCopy { document, .. }
        | Event::Archiving { document, .. }
        | Event::Printing { document, .. }
        | Event::Extracted { document, .. }
        | Event::Beep { document, .. }
        | Event::Console { document, .. }
        | Event::ScriptAsking { document, .. }
        | Event::AskingToRunScripts { document, .. } => Some(*document),
        _ => None,
    }
}

/// The sentence for `count` events of the kind `named` that nobody asked for.
fn not_asked_for(named: &str, count: usize) -> String {
    let times = if count > 1 {
        format!(", {count} times over")
    } else {
        String::new()
    };
    format!(
        "the confined viewer sent {named} that nobody asked it for{times}, and nothing was done with it"
    )
}

#[cfg(test)]
#[path = "asked/tests.rs"]
mod tests;

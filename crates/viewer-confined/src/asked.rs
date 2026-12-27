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
//! | `Extracted`, a fragment's | an `Open` that carried a fragment | the same |
//! | `Archiving` | an `Archive` of the same target and profile | once |
//! | `Printing` | `Print(Start)` | once |
//!
//! Two answers come later than the command, and the claim waits with them. A question at the reader's
//! *ask* level takes it: the yes to that question releases it, and a no ends it, but for the two
//! questions of a print that is made either way. An embedded file whose key the document opened
//! without takes it as well: the `Open` that brings the key releases it (ISO 32000-2 §7.6.6).
//!
//! **Everything else passes**, for one of two reasons, and [`Claim::of`] names each event under its
//! own. It changes only what this window shows. Or it is the document's to raise at any moment, by a
//! script, a timer or a page's own action: a link, a form to send, a file to read, a clip to play. A
//! worker that raises one unasked has no more than a hostile document has, and the reader's level for
//! each is what stands in front of both.

use std::collections::{BTreeMap, VecDeque};

use pdf_model::restriction::Operation;
use viewer_core::{Archiving, Command, Event, Extraction, Printing, QuestionNumber};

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
    FileOfTheFragment,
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
                Extraction::Fragment => (Self::FileOfTheFragment, "an embedded file to open"),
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

    /// How many events it answers for.
    const fn times(&self) -> usize {
        match self {
            Self::File | Self::FileOfTheFragment => MOST_FILES,
            Self::Copy | Self::Save | Self::WholeCopy | Self::Conversion(_) | Self::Print => 1,
        }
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
            let Some((wanted, named)) = Claim::of(&event) else {
                admitted.push(event);
                continue;
            };
            let claim = claims
                .iter_mut()
                .find(|(claim, taken)| *claim == wanted && *taken < claim.times());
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
            Command::Copy => vec![Claim::Copy],
            Command::Save | Command::SaveRevocation => vec![Claim::Save],
            Command::SaveFreshCopy { .. } => vec![Claim::WholeCopy],
            Command::Extract { .. } => vec![Claim::File],
            Command::Archive(asked) => vec![Claim::Conversion(asked.clone())],
            Command::Print(Printing::Start(_)) => vec![Claim::Print],
            Command::Open { fragment, .. } => {
                self.key_wanted = false;
                let mut claims = std::mem::take(&mut self.for_a_key);
                if fragment.is_some() && !claims.contains(&Claim::FileOfTheFragment) {
                    claims.push(Claim::FileOfTheFragment);
                }
                claims
            }
            _ => Vec::new(),
        }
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
        if left.is_empty() {
            return;
        }
        let asking = events.iter().find_map(|event| match event {
            Event::Asking {
                number, operation, ..
            } => Some((*number, *operation)),
            _ => None,
        });
        if let Some((question, operation)) = asking {
            if self.questions.len() >= MOST_QUESTIONS {
                self.questions.pop_front();
            }
            self.questions.push_back(Behind {
                question,
                operation,
                claims: left,
            });
        } else if self.key_wanted {
            // One prompt serves every file reached before it is answered.
            for claim in left {
                if matches!(claim, Claim::File | Claim::FileOfTheFragment)
                    && !self.for_a_key.contains(&claim)
                {
                    self.for_a_key.push(claim);
                }
            }
        }
    }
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
        | Event::Extracted { document, .. } => Some(*document),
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

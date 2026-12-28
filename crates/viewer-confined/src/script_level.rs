//! What the reader's level for scripts, and the person where it asks, let a document's scripts do
//! (ADR 10554).
//!
//! **Held on this side of the pipe and not left to the worker**: a level is the reader's only where a
//! worker that was taken over cannot raise what the level forbids (`CLAUDE.md`, *A document's restrictions
//! are the reader's to set*). At `off`, the default, no runner of this window's runs, so no beep, no console
//! and no box to type into can be a script's; at `ask` nothing does until the person has said yes.
//!
//! **A yes is one document's.** The answer names the document, and so does every event of a script's, so
//! those are held to it. A run does not: the worker names a run by its relay's number, which it makes up. So
//! a run needs a yes for one of the worker's documents, and a worker that was taken over could spend one
//! document's yes on another's script — or on its own, which it could as well have called that document's.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::restriction::Operation;
use viewer_core::{Command, DocumentId, Event, QuestionNumber, Scripting};

/// The level this window sent, and the documents whose scripts the person allowed.
#[derive(Debug, Clone, Default)]
pub(crate) struct ScriptLevel {
    /// Whether the level runs them without asking.
    on: bool,
    /// Whether the level asks first.
    ask: bool,
    /// The documents the person said yes to. A yes stands whenever the level asks again, as the
    /// worker's viewer keeps it, and goes with its document.
    yes: BTreeSet<DocumentId>,
    /// The documents that wait for the answer about their processing (ISO 32000-2 §12.11.6), each beside
    /// the one open under its name.
    waiting: BTreeMap<DocumentId, Waiting>,
    /// The one of those let go on by the command whose answer is being read, and whether its scripts run.
    let_in: Option<(DocumentId, bool)>,
}

/// The most documents that wait at once. A choice: a window has one arriving, and a worker that names more
/// makes this side hold no more.
const MOST_WAITING: usize = 64;

/// A document that waits for the answer about its processing.
#[derive(Debug, Clone, Copy)]
struct Waiting {
    /// The question about it.
    question: QuestionNumber,
    /// Whether the person said yes to its scripts, in the worker this one replaced.
    yes: bool,
}

impl ScriptLevel {
    /// Notes `command`, once everything the commands before it caused has been noted.
    ///
    /// **An opening that is tried takes no yes away.** The document stays open where the password is
    /// wrong, the file cannot be read or the person's edits hold it, and its scripts run on; only
    /// [`Event::Opened`] says that another has its place (ADR 10655).
    pub(crate) fn told(&mut self, command: &Command) {
        self.let_in = None;
        let question = match command {
            Command::InAnswerTo { question, .. } => Some(*question),
            _ => None,
        };
        match command.bare() {
            Command::Scripts(scripting) => {
                self.on = matches!(scripting, Scripting::Run(_));
                self.ask = matches!(scripting, Scripting::Ask(_));
            }
            Command::AnswerScripts { document, proceed } => self.answered(*document, *proceed),
            Command::Reopened {
                document,
                scripts: Some(proceed),
                ..
            } => match self.waiting.get_mut(document) {
                Some(waiting) => waiting.yes = *proceed,
                None => self.answered(*document, *proceed),
            },
            Command::Answer { document, proceed } => {
                let answers = self.waiting.get(document).is_some_and(|waiting| {
                    question.is_none_or(|question| question == waiting.question)
                });
                if answers
                    && let Some(waiting) = self.waiting.remove(document)
                    && *proceed
                {
                    self.let_in = Some((*document, waiting.yes));
                }
            }
            // One file arrives under a name at a time.
            Command::Open { id, .. } => {
                self.waiting.remove(id);
            }
            Command::Close(document) => self.gone(*document),
            _ => {}
        }
    }

    /// Notes `event`: another document in the place of one, or one gone, takes its yes along.
    pub(crate) fn heard(&mut self, event: &Event) {
        match event {
            Event::Opened { document, .. } => {
                let yes = self.let_in.take() == Some((*document, true));
                self.answered(*document, yes);
            }
            Event::Asking {
                document,
                operation: Operation::Process,
                number,
                ..
            } => {
                let waiting = Waiting {
                    question: *number,
                    yes: false,
                };
                if self.waiting.len() < MOST_WAITING || self.waiting.contains_key(document) {
                    self.waiting.insert(*document, waiting);
                }
            }
            Event::Closed(document) => self.gone(*document),
            _ => {}
        }
    }

    /// The person's answer about the document open under this name.
    fn answered(&mut self, document: DocumentId, proceed: bool) {
        if proceed {
            self.yes.insert(document);
        } else {
            self.yes.remove(&document);
        }
    }

    /// Nothing is open or arriving under this name any more.
    fn gone(&mut self, document: DocumentId) {
        self.yes.remove(&document);
        self.waiting.remove(&document);
    }

    /// Whether the scripts of `document` run.
    pub(crate) fn runs(&self, document: DocumentId) -> bool {
        self.on || (self.ask && self.yes.contains(&document))
    }

    /// Why no script of any document runs, or `None` where one's may.
    pub(crate) fn forbids_a_run(&self) -> Option<&'static str> {
        match (self.on, self.ask) {
            (true, _) => None,
            (false, false) => Some("this window's level for scripts is off"),
            // A document let go on runs its opening scripts before its opening is heard.
            (false, true) => (self.yes.is_empty() && self.let_in.is_none_or(|(_, yes)| !yes))
                .then_some("this window's level for scripts asks first, and nobody has said yes"),
        }
    }

    /// Whether the level asks.
    pub(crate) const fn asks(&self) -> bool {
        self.ask
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use pdf_model::restriction::Operation;
    use viewer_core::{Command, DocumentId, Event, QuestionNumber, ScriptRunners, Scripting};

    use super::ScriptLevel;
    use crate::window_runners::tests::Makes;

    const ONE: DocumentId = DocumentId(1);
    const TWO: DocumentId = DocumentId(2);

    fn at_ask() -> ScriptLevel {
        let mut level = ScriptLevel::default();
        let maker: Arc<dyn ScriptRunners> = Arc::new(Makes);
        level.told(&Command::Scripts(Scripting::Ask(maker)));
        level
    }

    /// The same, with a yes for the document open under [`ONE`].
    fn allowed() -> ScriptLevel {
        let mut level = at_ask();
        level.told(&open(ONE));
        level.heard(&opened(ONE));
        level.told(&answer(ONE, true));
        assert!(level.runs(ONE));
        level
    }

    fn answer(document: DocumentId, proceed: bool) -> Command {
        Command::AnswerScripts { document, proceed }
    }

    fn open(id: DocumentId) -> Command {
        Command::Open {
            id,
            bytes: Vec::new().into(),
            password: None,
            fragment: None,
        }
    }

    fn opened(document: DocumentId) -> Event {
        Event::Opened { document, pages: 1 }
    }

    /// §12.11.6's question about a file for [`ONE`]'s place, and its answer.
    fn may_it_be_processed(number: u64) -> Event {
        Event::Asking {
            document: ONE,
            operation: Operation::Process,
            notes: Vec::new(),
            number: QuestionNumber::new(number),
        }
    }

    fn process(number: u64, proceed: bool) -> Command {
        let answer = Command::Answer {
            document: ONE,
            proceed,
        };
        answer.in_answer_to(QuestionNumber::new(number))
    }

    /// What a worker that replaced another is told of the person's answer.
    fn again() -> Command {
        Command::Reopened {
            document: ONE,
            presented: true,
            scripts: Some(true),
        }
    }

    /// Finding 3404-C03: a yes is the document's it was given for, a no takes it back, and it goes with
    /// the document.
    #[test]
    fn a_yes_is_one_documents() {
        let mut level = at_ask();
        assert!(!level.runs(ONE) && level.forbids_a_run().is_some());
        level.told(&answer(ONE, true));
        assert!(level.runs(ONE) && !level.runs(TWO));
        assert!(level.forbids_a_run().is_none());
        level.told(&answer(ONE, false));
        assert!(!level.runs(ONE) && level.forbids_a_run().is_some());

        for gone in [opened(ONE), Event::Closed(ONE)] {
            let mut level = allowed();
            level.heard(&gone);
            assert!(!level.runs(ONE), "{gone:?}");
        }
        let mut level = allowed();
        level.told(&Command::Close(ONE));
        assert!(!level.runs(ONE));
    }

    /// Finding 3423-C02: an opening that comes to nothing leaves the document open and its yes with it,
    /// and the one that comes to something takes it, as does one nobody sent for.
    #[test]
    fn a_yes_outlives_an_opening_that_comes_to_nothing() {
        let nothing = [
            Event::PasswordRequired { document: ONE },
            Event::OpenFailed {
                document: ONE,
                reason: "no pages".to_owned(),
            },
            // What the viewer says where the person's unsaved edits hold the document in its place.
            Event::Reported {
                document: ONE,
                page: None,
                notes: vec!["not followed".to_owned()],
            },
        ];
        for heard in nothing {
            let mut level = allowed();
            level.told(&open(ONE));
            level.heard(&heard);
            assert!(level.runs(ONE), "{heard:?}");
            assert!(level.forbids_a_run().is_none(), "{heard:?}");
            // The password again, and right.
            let mut tried = level.clone();
            tried.told(&open(ONE));
            tried.heard(&opened(ONE));
            assert!(!tried.runs(ONE), "{heard:?}");
            // Or a yes said again, and another document in the place of this one.
            level.told(&answer(ONE, true));
            level.heard(&opened(ONE));
            assert!(!level.runs(ONE), "{heard:?}");
        }
    }

    /// A file whose processing is asked about leaves the open one's yes alone until it is let go on, and
    /// has none of its own then. A no leaves everything as it was.
    #[test]
    fn a_file_that_waits_to_be_processed_takes_no_yes() {
        let mut level = allowed();
        level.told(&open(ONE));
        level.heard(&may_it_be_processed(7));
        assert!(level.runs(ONE));
        let mut declined = level.clone();
        declined.told(&process(7, false));
        assert!(declined.runs(ONE));
        level.told(&process(7, true));
        level.heard(&opened(ONE));
        assert!(!level.runs(ONE));
    }

    /// A worker that replaces another is told the person's answer, before or after the document has
    /// opened in it: before, where §12.11.6's question about it stands. The next document in its place
    /// is asked about again.
    #[test]
    fn a_yes_given_again_outlives_the_opening_it_is_for() {
        let mut before = at_ask();
        before.told(&open(ONE));
        before.heard(&may_it_be_processed(7));
        before.told(&again());
        assert!(before.forbids_a_run().is_some(), "it is not let go on yet");
        before.told(&process(7, true));
        assert!(
            before.forbids_a_run().is_none(),
            "its opening scripts run before its opening is heard"
        );
        before.heard(&opened(ONE));
        assert!(before.runs(ONE));
        let mut after = at_ask();
        after.told(&open(ONE));
        after.heard(&opened(ONE));
        after.told(&again());
        assert!(after.runs(ONE));
        for mut level in [before, after] {
            level.heard(&opened(ONE));
            assert!(!level.runs(ONE));
        }
    }

    /// The answer carried over is for the file that waited: not for one that opens after a no to it, nor
    /// for one that opens later than the answer to its question was read, nor for one a second opening
    /// brought.
    #[test]
    fn an_answer_carried_over_is_for_no_other_file() {
        let waits = || {
            let mut level = at_ask();
            level.told(&open(ONE));
            level.heard(&may_it_be_processed(7));
            level.told(&again());
            level
        };
        for between in [
            vec![process(7, false)],
            vec![process(7, true), Command::Presented],
            vec![open(ONE)],
            vec![process(6, true)],
        ] {
            let mut level = waits();
            for command in &between {
                level.told(command);
            }
            level.heard(&opened(ONE));
            assert!(!level.runs(ONE), "{between:?}");
        }
    }
}

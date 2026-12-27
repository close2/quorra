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

use std::collections::BTreeSet;

use viewer_core::{Command, DocumentId, Event, Scripting};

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
    /// The documents sent to be opened that have not opened, so that a yes carried over to a worker
    /// that replaced another outlives the opening it is for, and no later one.
    arriving: BTreeSet<DocumentId>,
}

impl ScriptLevel {
    /// Notes `command`, once everything the commands before it caused has been noted.
    pub(crate) fn told(&mut self, command: &Command) {
        match command.bare() {
            Command::Scripts(scripting) => {
                self.on = matches!(scripting, Scripting::Run(_));
                self.ask = matches!(scripting, Scripting::Ask(_));
            }
            Command::AnswerScripts { document, proceed }
            | Command::Reopened {
                document,
                scripts: Some(proceed),
                ..
            } => {
                if *proceed {
                    self.yes.insert(*document);
                } else {
                    self.yes.remove(document);
                }
            }
            Command::Open { id, .. } => {
                self.yes.remove(id);
                self.arriving.insert(*id);
            }
            Command::Close(document) => {
                self.yes.remove(document);
                self.arriving.remove(document);
            }
            _ => {}
        }
    }

    /// Notes `event`: another document in the place of one, or one gone, takes its yes along.
    pub(crate) fn heard(&mut self, event: &Event) {
        match event {
            Event::Opened { document, .. } => {
                if !self.arriving.remove(document) {
                    self.yes.remove(document);
                }
            }
            Event::Closed(document) => {
                self.yes.remove(document);
            }
            _ => {}
        }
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
            (false, true) => self
                .yes
                .is_empty()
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

    use viewer_core::{Command, DocumentId, Event, ScriptRunners, Scripting};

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
            level.told(&answer(ONE, true));
            level.heard(&gone);
            assert!(!level.runs(ONE), "{gone:?}");
        }
        for gone in [open(ONE), Command::Close(ONE)] {
            level.told(&answer(ONE, true));
            level.told(&gone);
            assert!(!level.runs(ONE), "{gone:?}");
        }
    }

    /// A worker that replaces another is told the person's answer, before or after the document has
    /// opened in it: before, where §12.11.6's question about it stands. The next document in its place
    /// is asked about again.
    #[test]
    fn a_yes_given_again_outlives_the_opening_it_is_for() {
        let again = Command::Reopened {
            document: ONE,
            presented: true,
            scripts: Some(true),
        };
        let mut before = at_ask();
        before.told(&open(ONE));
        before.told(&again);
        before.heard(&opened(ONE));
        assert!(before.runs(ONE));
        let mut after = at_ask();
        after.told(&open(ONE));
        after.heard(&opened(ONE));
        after.told(&again);
        assert!(after.runs(ONE));
        for mut level in [before, after] {
            level.heard(&opened(ONE));
            assert!(!level.runs(ONE));
        }
    }
}

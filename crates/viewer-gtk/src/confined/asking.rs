//! A restriction's *ask* in the confined window: the in-process window's question, put for what the
//! worker's viewer holds (ADR 5446).
//!
//! `CLAUDE.md`'s *ask* level makes the viewer hold an operation a document restricts — §12.11.6's
//! processing, Table 22's printing, assembling or copying, §12.8.2.2's changes — and raise
//! `Event::Asking`; the held operation is the worker's viewer's, and `Command::Answer` releases or
//! forgets it there. So this side does what `viewer_host::native_window` does for every in-process
//! window: the question in [`viewer_host::asked`]'s words, titled by what it is about, and the
//! answer sent, with a `no` said because the viewer says nothing on one (ADR 0814). What a `yes`
//! releases — a print's grant, an archive's, a document opened — comes back as the event this window
//! already serves.
//!
//! Every question this window puts stands in a window of its own and says which file raised it:
//! a yes about one that has gone since — a link's file opened in its place, or the worker started
//! afresh — is said and carried out nowhere ([`ConfinedWindow::still_asks`], ADR 9837).

use std::rc::Rc;

use viewer_core::{Command, DocumentId, Event, QuestionNumber};
use viewer_host::asker::{ASKER_GONE, Asker, Whereabouts};

use super::ConfinedWindow;

impl ConfinedWindow {
    /// The file in this tab now, as the one that asks.
    pub(super) fn asker(&self) -> Asker {
        self.files.asker(super::DOCUMENT)
    }

    /// Whether the file that asked is still the one in this tab, saying so where it is not.
    pub(super) fn still_asks(&mut self, asker: Asker) -> bool {
        let here = self.files.whereabouts(asker) == Whereabouts::Here;
        if !here {
            self.say(ASKER_GONE);
        }
        here
    }

    /// Follows `event`: where the file in this tab has gone, what is fetched for it answers nobody
    /// here, and its script's dialogue comes down with the script that waited.
    pub(super) fn follow_the_file(&mut self, event: &Event) {
        let Some(document) = self.files.follow(event) else {
            return;
        };
        if let Some(fetches) = self.fetches.as_mut() {
            fetches.file_gone(document);
        }
        if self.script_dialogue.is_some() {
            self.withdraw_script_question();
        }
    }

    /// `Event::Asking`: `operation` restricted by the document, held by the worker's viewer until
    /// the person answers the in-process window's question.
    pub(super) fn ask_whether_to_proceed(
        &mut self,
        document: DocumentId,
        operation: pdf_model::restriction::Operation,
        notes: &[String],
        number: QuestionNumber,
    ) {
        // §12.11.6's processing is about a file that has not opened, whatever stands in this tab,
        // and that file is the worker's that holds it.
        let worker = self.workers;
        let asker = (operation != pdf_model::restriction::Operation::Process).then(|| self.asker());
        let me = self.me.clone();
        let words = viewer_host::asked(operation, notes);
        crate::host::question_window(
            &self.window,
            viewer_host::Subject::Restricted.title(),
            &words,
            Rc::new(move |proceed| {
                if let Some(this) = me.upgrade() {
                    let mut this = this.borrow_mut();
                    if this.workers != worker {
                        this.say(ASKER_GONE);
                    } else if !proceed || asker.is_none_or(|asker| this.still_asks(asker)) {
                        this.answered(document, operation, proceed, number);
                    }
                }
            }),
        );
    }

    /// The person's answer, as `viewer_host::native_window` gives it: a `no` said by name, then the
    /// answer sent to the viewer that holds the operation.
    fn answered(
        &mut self,
        document: DocumentId,
        operation: pdf_model::restriction::Operation,
        proceed: bool,
        number: QuestionNumber,
    ) {
        if !proceed {
            self.say(&viewer_host::declined(operation));
        }
        self.dispatch(Command::Answer { document, proceed }.in_answer_to(number));
    }
}

//! §7.5.6's save from the confined window: the worker writes the update's bytes, this side writes
//! the file (ADR 5167).
//!
//! **The seam is the in-process window's.** A save is `Command::Save` with Table 166's clock
//! before it ([`viewer_host::modification::before`]) and, where the document claims ISO 14289 and
//! the save writes text the person typed, the language they type in: the reader's word, or the
//! question put once with GTK's own dialogue ([`crate::host::typing_question`]) and remembered for
//! the window's life ([`viewer_host::typing::Typing`], ADR 5125). Whether the save would read it is
//! the worker's viewer's answer to `Query::SaveReadsTypingLanguage`, which the courier asks with
//! each exchange while the document holds an unsaved edit.
//!
//! **The broker writes, the worker never opens a path.** `Event::Appended` carries what the update
//! appends across the pipe and nothing of the document, and [`viewer_host::saving::appended`]
//! copies the file the worker was handed and writes the update after it, beside the document and
//! never over it (ADRs 4031, 10158). A document held in memory has no file to copy, and its
//! `Event::Saved` is the file whole, which [`viewer_host::saving::saved_update`] writes only where
//! it begins with the document's own bytes, as §7.5.6 makes every update do (review 2385's W01, ADR
//! 4039): a worker's answer is untrusted, and `quorra-confined` checks it the same way (ADR 5415).
//! The worker's confinement is unchanged: it can name no file and was given none.

use gtk4::prelude::*;
use viewer_core::{Answer, Command, Query};
use viewer_host::answering::Answering as _;
use viewer_host::typing::Step;

use super::ConfinedWindow;
use super::filling::later;

impl ConfinedWindow {
    /// A person asked to save: the clock, the language where it is stated, and the save, to the
    /// worker in that order — or the save held while the person is asked.
    pub(super) fn save(&mut self) {
        let reads = matches!(
            self.heard.query(Query::SaveReadsTypingLanguage),
            Answer::SaveReadsTypingLanguage(true)
        );
        let step = self
            .strip
            .typing
            .borrow_mut()
            .ahead(&Command::Save, || reads);
        match step {
            Step::Run(language) => {
                if let Some(clock) = viewer_host::modification::before(&Command::Save) {
                    self.dispatch(clock);
                }
                if let Some(language) = language {
                    self.dispatch(language);
                }
                self.dispatch(Command::Save);
            }
            Step::Ask(question) => self.ask_typing_language(&question),
            Step::Waiting => {
                self.say("the save waits for the language you type in; answer the question first");
            }
        }
    }

    /// The language question, over this window, its answers given back to this document.
    fn ask_typing_language(&self, question: &viewer_host::typing::Question) {
        let me = self.me.clone();
        let standing = self.kept.standing();
        let answered = move |text: String| {
            later(&me, move |window| {
                window.typing_language_answered(&text, standing);
            });
        };
        let me = self.me.clone();
        let withdrawn = move || later(&me, ConfinedWindow::typing_language_withdrawn);
        crate::host::typing_question(self.window.upcast_ref(), question, answered, withdrawn);
    }

    /// The person answered with `answer`: the window keeps it and says so, and makes the save
    /// that asked; a tag of the wrong shape puts the question again with the reason
    /// (`NativeWindow::typing_language_answered`'s steps). A save asked for in the document that was
    /// `standing` here is made in no other (ADR 9993).
    pub(super) fn typing_language_answered(&mut self, answer: &str, standing: u64) {
        let answered = self.strip.typing.borrow_mut().answered(answer);
        match answered {
            Ok((said, held)) => {
                self.say(&said);
                if held && self.kept.standing() == standing {
                    self.save();
                } else if held {
                    self.say(viewer_host::asker::ASKER_GONE);
                }
            }
            Err(again) => {
                self.say(&again.refused);
                self.ask_typing_language(&again);
            }
        }
    }

    /// The question was closed unanswered: nothing is saved, and the next save asks again.
    fn typing_language_withdrawn(&mut self) {
        let held = self.strip.typing.borrow_mut().withdrawn();
        if held {
            self.say(
                "not saved: the language you type in was not answered, and the next save asks again",
            );
        }
    }

    /// The events of a save: the update written, ADR 4219's offer of a whole copy, and the copy.
    pub(super) fn saving(&mut self, event: viewer_core::Event) {
        match event {
            viewer_core::Event::Saved {
                document,
                save,
                bytes,
            } => self.saved((document, save), &bytes),
            viewer_core::Event::Appended {
                document,
                save,
                update,
            } => self.appended((document, save), &update),
            viewer_core::Event::FreshCopyOffered {
                document,
                refusal,
                carried,
            } => self.fresh_copy_offered(document, &refusal, carried),
            viewer_core::Event::FreshCopy {
                document,
                save,
                bytes,
            } => self.fresh_copy((document, save), &bytes),
            _ => {}
        }
    }

    /// `Event::Saved`: the update the worker's viewer wrote, written beside the document by
    /// [`viewer_host::saving::saved_update`] on this side, once the update is checked to extend the
    /// file. One the person did not ask for never arrives (ADR 10442).
    /// The worker is told once the update is on disk, which takes its unsaved mark off
    /// (ADR 8415).
    pub(super) fn saved(
        &mut self,
        save: (viewer_core::DocumentId, viewer_core::SaveNumber),
        bytes: &[u8],
    ) {
        self.write_the_save(save, |path, handed| {
            viewer_host::saving::saved_update(path, handed, bytes)
        });
    }

    /// `Event::Appended`: [`Self::saved`], for a document this window opened on disk. The worker
    /// sent what the update appends, and [`viewer_host::saving::appended`] copies the file it was
    /// handed under it (ADR 10158).
    fn appended(
        &mut self,
        save: (viewer_core::DocumentId, viewer_core::SaveNumber),
        update: &viewer_core::Appended,
    ) {
        self.write_the_save(save, |path, handed| {
            viewer_host::saving::appended(path, handed, update)
        });
    }

    /// The save the person asked for, written by `write` from the document's path and the file the
    /// worker was handed.
    fn write_the_save(
        &mut self,
        (document, save): (viewer_core::DocumentId, viewer_core::SaveNumber),
        write: impl FnOnce(&std::path::Path, &pdf_syntax::FileBytes) -> Result<String, String>,
    ) {
        let Some(handed) = self.file.handed() else {
            self.say("the worker sent a saved document before it was handed one, and nothing was written");
            return;
        };
        let said = write(self.file.path(), handed);
        if said.is_ok() {
            self.kept.saved(save);
            self.dispatch(Command::Written { document, save });
        }
        self.say(&said.unwrap_or_else(|refusal| refusal));
    }
}

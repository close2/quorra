//! ISO 19005's conversion in the confined window: asked of the worker's policy, granted, and run
//! in `quorra-transform-worker` over the file this window holds (ADR 4444, `doc/questions/A1751`).
//!
//! **Neither side of this window's pipe converts.** The worker that holds the document asks
//! Table 22's bit 11 at the reader's level and answers with the grant, whose bytes stay on its
//! side; this process opens the file it already opens to hand the worker, and gives it to a
//! second confined worker through `viewer_host::archiving::Converter` — the one the other windows
//! use — so this process still parses no document. That is also why a missing worker is not
//! offered the in-process conversion the other windows offer: this window's process is the one
//! that reads none.
//!
//! **An encrypted document converts with the password it was opened with** (ADR 4554): the card's
//! answer is kept beside the path it opened, as a `Secret`, and lent to the conversion, which hands
//! it to the transform worker on the descriptor its command line names — the one channel every
//! window's conversion uses, never a file, an argument or a line said.

use viewer_core::{Archiving, Command, DocumentId};
use viewer_host::archiving::{Arrived, NotStarted};

use crate::Host;

impl Host {
    /// Shift+A: the conversion `--archive` chose, asked of the worker's policy; with none chosen,
    /// or with Control held (the chooser again of the other windows), how to choose, since this
    /// window draws no chooser.
    pub(crate) fn ask_to_archive(&mut self, again: bool) {
        match viewer_host::archiving::pressed_without_a_chooser(self.reader.archive.as_ref(), again)
        {
            Ok(asked) => self.dispatch(Command::Archive(asked)),
            Err(said) => viewer_host::say!("note: {said}"),
        }
    }

    /// The grant: the conversion starts in `quorra-transform-worker` over this window's file.
    pub(crate) fn start_archiving(&mut self, document: DocumentId, asked: Archiving) {
        let bytes = match self.file.read() {
            Ok(bytes) => bytes,
            Err(error) => {
                viewer_host::say!(
                    "note: cannot convert {}: {error}",
                    self.file.path().display()
                );
                return;
            }
        };
        let password = self.file.password();
        match self.converter.start(
            document,
            self.file.path().to_owned(),
            bytes,
            asked,
            password,
            None,
        ) {
            Ok(said) | Err(NotStarted::Busy(said) | NotStarted::NoThread(said)) => {
                viewer_host::say!("note: {said}");
            }
            Err(NotStarted::Refused(lines)) => {
                for line in lines {
                    viewer_host::say!("note: {line}");
                }
            }
            Err(NotStarted::WorkerMissing(question)) => {
                let said = self.converter.answer_unconfined(false, None);
                viewer_host::say!(
                    "note: {} This window's process parses no document, so it does not offer \
                     to convert in itself: {said}",
                    question.reasons
                );
            }
        }
    }

    /// Shift+Escape: the conversion running is stopped and nothing written; with none running,
    /// Escape's own abort.
    pub(crate) fn stop_archiving(&mut self) {
        match self.converter.stop() {
            Some(said) => viewer_host::say!("note: {said}"),
            None => self.abort(),
        }
    }

    /// What the conversion said since the last look, and the file written beside the document once
    /// it finishes.
    pub(crate) fn take_the_conversions(&mut self) {
        for arrived in self.converter.collect() {
            match arrived {
                Arrived::Started(_) => {}
                Arrived::Said(line) | Arrived::Stopped(line) => viewer_host::say!("note: {line}"),
                Arrived::Finished { path, converted } => viewer_host::say!(
                    "note: {}",
                    viewer_host::archiving::write_beside(&path, &converted)
                ),
            }
        }
    }
}

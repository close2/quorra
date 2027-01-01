//! What page one does not need, read beside it on a thread of its own, and stopped once the window
//! no longer wants it.
//!
//! [`viewer_core::Preparation`] is the work — §12.3.3's outline and §7.7.3's page tree, placed —
//! and every window runs it on a thread once its document has opened (ADRs 1543, 1553).
//! A signed document's report is made the same way once the window asks for it (ADR 10232), and
//! every file of a document is found so once the list of them is in sight (ADR 11687).
//! [`Preparing`] is that thread as a window holds it: the answer it waits for and the flag that
//! stops it. **The answer is wanted for as long as the window holds this**, so dropping it raises
//! the flag: a window that closes, and a window whose document is closed or replaced before the
//! answer lands ([`Preparing::forget_if_superseded`]), stop the work at the next of its parts
//! rather than let it read a document nobody will be shown to its end (ADRs 6805, 6845).

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use viewer_core::{Command, DocumentId, Preparation, PreparationStop, Prepared};

/// A [`Preparation`] running on a thread of its own, held by the window that wants its answer.
///
/// Dropping it raises the preparation's [`PreparationStop`]: nothing else holds the receiving end,
/// so a dropped `Preparing` is an answer nobody will take.
#[derive(Debug)]
pub struct Preparing {
    /// The document the preparation was taken for.
    document: DocumentId,
    /// Where the thread puts what it read.
    answer: Receiver<Prepared>,
    /// The preparation's flag, raised when this is dropped.
    stop: PreparationStop,
    /// Whether it reads the outline.
    outline: bool,
}

impl Preparing {
    /// Runs `preparation` on a new thread, calling `answered` there once the answer is sent and
    /// the window still holds this — the wake a window whose loop sleeps until told needs.
    #[must_use]
    pub fn start(preparation: Preparation, answered: impl FnOnce() + Send + 'static) -> Self {
        let document = preparation.document();
        let stop = preparation.stopper();
        let outline = preparation.reads_the_outline();
        let (send, answer) = channel();
        std::thread::spawn(move || {
            // A window that has dropped this has nobody to give the answer to, and nothing to wake.
            if send.send(preparation.run()).is_ok() {
                answered();
            }
        });
        Self {
            document,
            answer,
            stop,
            outline,
        }
    }

    /// Whether the outline is what is being read, which a window's contents wait for; a report
    /// being made (ADR 10232) and files being looked for (ADR 11687) hold up nothing.
    #[must_use]
    pub const fn reads_the_outline(&self) -> bool {
        self.outline
    }

    /// The answer, if the thread has sent it: [`TryRecvError::Empty`] while it reads, and
    /// [`TryRecvError::Disconnected`] where it ended without one, which leaves the first use to
    /// read it instead.
    ///
    /// # Errors
    ///
    /// Those two, as [`Receiver::try_recv`] gives them.
    pub fn try_take(&self) -> Result<Prepared, TryRecvError> {
        self.answer.try_recv()
    }

    /// A second handle on the preparation's flag, for a test to read once this is gone.
    #[must_use]
    pub fn stopper(&self) -> PreparationStop {
        self.stop.clone()
    }

    /// Whether `command` closes or replaces the document this was taken for: a
    /// [`Command::Close`] of it, or a [`Command::Open`] under its identity, which `viewer-core`
    /// makes a replacement of what was open there.
    #[must_use]
    pub fn superseded_by(&self, command: &Command) -> bool {
        match command {
            Command::Close(id) | Command::Open { id, .. } => *id == self.document,
            _ => false,
        }
    }

    /// Drops what `slot` holds, raising its flag, where `command` closes or replaces its
    /// document; a window calls this with every command before the core handles it.
    ///
    /// Before rather than after, so that the preparation is stopped by the time the core has
    /// dropped the document it reads — the answer it would bring is one
    /// [`viewer_core::Viewer::prepared`] would drop anyway (trap 104).
    pub fn forget_if_superseded(slot: &mut Option<Self>, command: &Command) {
        if slot
            .as_ref()
            .is_some_and(|preparing| preparing.superseded_by(command))
        {
            *slot = None;
        }
    }
}

impl Drop for Preparing {
    fn drop(&mut self) {
        // Raised after an answer has been taken too, where it stops nothing: the thread has
        // already ended.
        self.stop.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viewer_core::Viewer;

    /// A document committed beside this crate, opened under `id`.
    fn opened(id: DocumentId) -> Viewer {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
        let bytes = std::fs::read(path).expect("the document is committed beside this crate");
        let mut viewer = Viewer::new(0, 0, 1.0);
        let _ = viewer
            .handle(Command::Open {
                id,
                bytes: bytes.into(),
                password: None,
                fragment: None,
            })
            .count();
        viewer
    }

    fn reopen(id: DocumentId) -> Command {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
        Command::Open {
            id,
            bytes: std::fs::read(path)
                .expect("the document is committed beside this crate")
                .into(),
            password: None,
            fragment: None,
        }
    }

    /// A close or a reopen of the document drops the preparation and raises its flag; a command
    /// about another document, or about nothing, leaves it running.
    #[test]
    fn a_close_or_a_reopen_of_its_document_stops_it_and_nothing_else_does() {
        let id = DocumentId(1);
        let viewer = opened(id);
        for (command, superseding) in [
            (Command::Close(DocumentId(2)), false),
            (reopen(DocumentId(2)), false),
            (Command::Focus(id), false),
            (Command::Close(id), true),
            (reopen(id), true),
        ] {
            let preparation = viewer.preparation().expect("nothing is prepared yet");
            let mut slot = Some(Preparing::start(preparation, || {}));
            let stop = slot.as_ref().map(Preparing::stopper).expect("just started");
            Preparing::forget_if_superseded(&mut slot, &command);
            assert_eq!(slot.is_none(), superseding, "{command:?} drops it");
            assert_eq!(stop.raised(), superseding, "{command:?} raises its flag");
        }
    }

    /// A window that closes drops what it holds, and the preparation is stopped with it.
    #[test]
    fn dropping_it_raises_the_flag() {
        let viewer = opened(DocumentId(1));
        let preparing = Preparing::start(
            viewer.preparation().expect("nothing is prepared yet"),
            || {},
        );
        let stop = preparing.stopper();
        assert!(!stop.raised());
        drop(preparing);
        assert!(stop.raised());
    }

    /// The answer an unstopped preparation sends is the one the window takes.
    #[test]
    fn an_unstopped_preparation_answers() {
        let mut viewer = opened(DocumentId(1));
        let (woken, wake) = channel();
        let preparing = Preparing::start(
            viewer.preparation().expect("nothing is prepared yet"),
            move || {
                let _ = woken.send(());
            },
        );
        wake.recv()
            .expect("the thread wakes the window once it has answered");
        let prepared = preparing.try_take().expect("the answer is waiting");
        let _ = viewer.prepared(prepared).count();
        assert!(viewer.preparation().is_none(), "both parts were read");
    }
}

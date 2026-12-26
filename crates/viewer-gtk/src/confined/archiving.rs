//! ISO 19005's conversion and §7.6's copy encrypted afresh, from the confined window (ADRs 5413,
//! 5414).
//!
//! **Both are the in-process window's, run from this side.** The worker's viewer is asked, so the
//! reader's level over Table 22's bit 11 and §7.5.6's refused update are decided where the document
//! is; what comes back is a grant or the bytes, and from there each is the in-process window's
//! steps: the archive key is [`viewer_host::archiving::pressed`], the choice is the in-process
//! dialogue ([`crate::host::archive_choice`]) and kept for the window's life, the grant is
//! [`viewer_host::archiving::Converter::start`] — `quorra-transform-worker`, confined, never this
//! process — and the file is written by [`viewer_host::archiving::write_beside`]. The refused
//! update's offer is [`viewer_host::saving::fresh_copy_question`] in the in-process chooser
//! ([`crate::host::fresh_copy_chooser`]), the answer is `Command::SaveFreshCopy` to the worker, and
//! its copy is written by [`viewer_host::saving::fresh_copy`].
//!
//! **The bytes converted are this side's, not the worker's.** `Event::Archiving` crosses without
//! the file (ADR 4444), and the conversion reads the document from the path this window opened, or
//! from the bytes it holds for a document that came out of another (§O.2.1) — what the in-process
//! window holds of the same document, and no more. A worker that is missing is refused rather than
//! asked about: the in-process window's question offers to convert in its own process, which parses
//! the document, and this window's process parses none (`quorra-confined`'s answer, ADR 4444).

use gtk4::prelude::*;
use viewer_core::{Archiving, Command, CopyProtection, DocumentId, HandlerCipher, Secret};
use viewer_host::archiving::{
    Arrived, CHOOSING, CHOOSING_TITLE, Choosing, NOT_CHOSEN, NotStarted, Pressed,
};

use super::filling::later;
use super::{ConfinedWindow, DOCUMENT};

impl ConfinedWindow {
    /// The archive key: Shift+A converts as the window has chosen, or puts the choice where nothing
    /// is chosen yet; with `again` (Control+Shift+A) the choice is put up whatever is held, starting
    /// on it (`viewer_host::WindowAct::Archive` and `ChooseArchive`, ADRs 1966, 1985).
    pub(super) fn archive_key(&mut self, again: bool) {
        let held = self.strip.archive.borrow().clone();
        let pressed = if again {
            Pressed::Choose(Choosing::starting_on(held.as_ref()))
        } else {
            viewer_host::archiving::pressed(held.as_ref())
        };
        match pressed {
            Pressed::Convert(command) => self.dispatch(command),
            Pressed::Choose(choosing) => self.offer_to_archive(choosing),
        }
    }

    /// The six targets and the shipped profiles, in the in-process window's dialogue, for the file that
    /// stands here now.
    fn offer_to_archive(&mut self, choosing: Choosing) {
        let (me, me_too) = (self.me.clone(), self.me.clone());
        let over = self.kept.standing();
        crate::host::archive_choice(
            self.window.upcast_ref(),
            choosing,
            move |asked| later(&me, move |window| window.archive_chosen(asked, over)),
            move || later(&me_too, |window| window.say(NOT_CHOSEN)),
        );
        self.say(&format!("{CHOOSING_TITLE}: {CHOOSING}"));
    }

    /// The person chose: the window keeps the choice for its life, says so, and asks the worker's
    /// viewer for the conversion of the file the chooser was put up over, and of none where another
    /// stands here by now (`NativeWindow::archive_chosen`'s steps, ADR 10348).
    fn archive_chosen(&mut self, asked: Archiving, over: u64) {
        self.say(&viewer_host::archiving::remembered(&asked));
        *self.strip.archive.borrow_mut() = Some(asked.clone());
        if self.kept.standing() != over {
            self.say(viewer_host::archiving::CHOSEN_FOR_ANOTHER);
            return;
        }
        self.dispatch(Command::Archive(asked));
    }

    /// `Event::Archiving`, the worker's grant: the conversion starts in `quorra-transform-worker`
    /// over this side's copy of the document, and wakes this window as the courier does.
    pub(super) fn archiving_granted(&mut self, asked: Archiving) {
        let bytes = match self.file.read() {
            Ok(bytes) => bytes,
            Err(error) => {
                self.say(&format!(
                    "cannot convert {}: {error}",
                    self.file.path().display()
                ));
                return;
            }
        };
        let password = self.file.password();
        let started = self.converter.start(
            DOCUMENT,
            self.file.path().to_owned(),
            bytes,
            asked,
            password,
            Some(Box::new(super::wake)),
        );
        match started {
            Ok(said) | Err(NotStarted::Busy(said) | NotStarted::NoThread(said)) => self.say(&said),
            Err(NotStarted::Refused(lines)) => {
                for line in &lines {
                    self.say(line);
                }
            }
            Err(NotStarted::WorkerMissing(question)) => {
                let said = self.converter.answer_unconfined(false, None);
                self.say(&format!(
                    "{} This window's process parses no document, so it does not offer to \
                     convert in itself: {said}",
                    question.reasons
                ));
            }
        }
    }

    /// Shift+Escape: the conversion running is stopped and nothing written; `false` where none
    /// runs, and the key is Escape's own.
    pub(super) fn stop_archiving(&mut self) -> bool {
        match self.converter.stop() {
            Some(said) => {
                self.say(&said);
                true
            }
            None => false,
        }
    }

    /// What the conversion said since the last look, in order, and the file written beside the
    /// document once it finishes.
    pub(super) fn take_the_conversions(&mut self) {
        for arrived in self.converter.collect() {
            match arrived {
                Arrived::Started(_) => {}
                Arrived::Said(line) | Arrived::Stopped(line) => self.say(&line),
                Arrived::Finished { path, converted } => {
                    let written = viewer_host::archiving::write_beside(&path, &converted);
                    self.say(&written);
                }
            }
        }
    }

    /// `Event::FreshCopyOffered`: the worker's viewer refused §7.5.6's update, and the in-process
    /// window's chooser offers the two copies, each answered to the worker.
    pub(super) fn fresh_copy_offered(
        &mut self,
        document: DocumentId,
        refusal: &str,
        carried: Option<HandlerCipher>,
    ) {
        self.owed.answered_with_an_offer();
        let question = viewer_host::saving::fresh_copy_question(refusal, carried);
        self.say(&question.words);
        let (me, me_too) = (self.me.clone(), self.me.clone());
        let asker = self.asker();
        crate::host::fresh_copy_chooser(
            self.window.upcast_ref(),
            &question,
            move || {
                later(&me, move |window| {
                    window.fresh_copy_chosen(document, CopyProtection::Carried, asker);
                });
            },
            move |user: Secret, owner: Secret| {
                later(&me_too, move |window| {
                    window.fresh_copy_chosen(
                        document,
                        CopyProtection::Revision6 {
                            user_password: user,
                            owner_password: owner,
                        },
                        asker,
                    );
                });
            },
        );
    }

    /// The person chose a copy: the worker's viewer writes it of the document the offer named,
    /// under `protection` (ADR 8417), where the file that `asker` stands for is here still.
    pub(super) fn fresh_copy_chosen(
        &mut self,
        document: DocumentId,
        protection: CopyProtection,
        asker: viewer_host::asker::Asker,
    ) {
        if !self.still_asks(asker) {
            return;
        }
        self.owed.asked_for_a_copy();
        self.dispatch(Command::SaveFreshCopy {
            document,
            protection,
        });
    }

    /// `Event::FreshCopy`: the whole copy the worker's viewer wrote, written beside the document by
    /// [`viewer_host::saving::fresh_copy`] on this side, where the person chose one.
    /// The worker is told once the copy is on disk, which takes its unsaved mark off (ADR 8415).
    pub(super) fn fresh_copy(&mut self, document: DocumentId, bytes: &[u8]) {
        if let Err(refusal) = self.owed.answered_with_a_copy(bytes.len()) {
            self.say(&refusal);
            return;
        }
        let said = viewer_host::saving::fresh_copy(self.file.path(), bytes);
        if said.is_ok() {
            self.kept.saved();
            self.dispatch(Command::Written { document });
        }
        self.say(&said.unwrap_or_else(|refusal| refusal));
    }
}

//! §12.5.6.6's free text and §12.5.6.15's file attachment in a `quorra_window`: drawn, typed into
//! and placed by `viewer_host::Annotating`, the gesture every other window keeps (ADRs 4148,
//! 8430).
//!
//! **The window carries the gesture out, and owes the caller only what a platform must draw.** As
//! with `e`'s mode (ADR 8398), handing `t` back would hand the caller the state machine: which
//! press starts the rectangle, which release ends it, which press is the way back into an
//! annotation this session made. Kept here, what a caller does is two dialogues of its platform's
//! own: an editor, owed as `QUORRA_OWED_FREE_TEXT` on what the annotation says and answered with
//! `quorra_window_set_free_text`, and a file chooser, whose path `quorra_window_attach_chosen`
//! reads — once, here, under `viewer_host::attaching`'s limit, as the toolkit windows read theirs.
//!
//! **A removal is offered as a list the window keeps** (ADR 8494): `quorra_window_offer_detach`
//! builds it with `viewer_host::attaching::detachable`, the construction every window's list is,
//! and the caller's dialogue reads the names and answers with a position, so the name removed is
//! the one the person was shown. `Edit::Detach` takes it out of §7.7.4's tree; a file §12.5.6.15's
//! annotation in the document carries is refused by name by the core, as in every window.

use std::path::Path;

use viewer_core::PointerAction;
use viewer_host::answering::NOT_ANSWERED_YET;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::{OpenedOver, Pointed, annotating, attaching, c_text, noting};

use super::Window;
use super::owed::Owed;
use crate::Status;

impl Window {
    /// `t`: arm the free text rectangle, or put down whatever is armed, said.
    pub(super) fn toggle_free_text(&mut self) {
        let said = self.state.showing.annotating.toggle_free_text();
        self.say(said);
        // `t` from `e`'s mode lets go of what was held, whose outline goes with it.
        self.repaint();
    }

    /// *Black Out…* and its like, but for the removal, whose words are a list ([`Self::list_of`]).
    pub(super) fn black_out(&mut self, act: viewer_host::blackout::Act) {
        self.put_the_bar_away();
        let _ = viewer_host::blackout::in_a_window::act(self, act);
        // What was held is let go of, and its outline goes with it.
        self.repaint();
    }

    /// One pointer event, `at` in device pixels of the viewport, offered to the gesture first: `true`
    /// where the gesture took it, so the page never sees it. In `e`'s mode it takes every one, since a
    /// press there holds rather than follows a link or selects text (ADR 8398).
    pub(super) fn annotate(&mut self, at: (f32, f32), action: PointerAction) -> bool {
        // A press beside the box ends the writing, and is about what is under it.
        if action == PointerAction::Pressed {
            self.put_the_bar_away();
            if noting::pressed_beside(self, Some(at)) {
                self.owe_what_moved();
            }
        }
        let pointed = annotating::pointed(self, at, action);
        self.after_the_gesture(pointed)
    }

    /// What the gesture made of an event of the pointer, owed to the caller; whether it took it.
    pub(super) fn after_the_gesture(&mut self, pointed: Pointed) -> bool {
        match pointed {
            Pointed::Page => return false,
            Pointed::Taken => {}
            Pointed::Noted => self.owe_what_moved(),
            Pointed::Arranged => self.repaint(),
            Pointed::Type(annotation, text) => {
                self.shown.typing_into = Some(annotation.with(text.clone()));
                self.owing.owe(Owed::FreeText(text));
            }
        }
        true
    }

    /// The answer to the editor: what the annotation says next as `Edit::SetFreeText`, or with
    /// `None` the editor closed and nothing sent.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no editor is owed or up.
    pub fn free_text_typed(&mut self, text: Option<&str>) -> Result<(), Status> {
        let typing = self.shown.typing_into.take().ok_or(Status::NoAnswer)?;
        if let Some(text) = text
            && let Some((annotation, held)) = typing.take(self, annotating::TYPED_FOR_ANOTHER)
        {
            let text = c_text::typed_over(&held, text);
            self.dispatch_to_the_shown(annotating::set_free_text(annotation, &text));
        }
        self.settle();
        Ok(())
    }

    /// The file a person chose in the caller's chooser, read here: into the document, or carried
    /// to the next press on the page where `to_page`. A path that names no file to attach is
    /// said, as the toolkit windows say it.
    pub fn attach_chosen(&mut self, path: &Path, to_page: bool) {
        match attaching::read_to_attach(path) {
            Err(refused) => self.say(&refused),
            Ok(chosen) if to_page => {
                let said = self.state.showing.annotating.carry(chosen);
                self.say(&said);
                self.repaint();
            }
            Ok(chosen) => self.dispatch(chosen.into_command(viewer_core::AttachHome::Document)),
        }
        self.settle();
    }

    /// Which file the document in front is, of all this program has shown: what a caller holds
    /// while its chooser is up, for [`Self::attach_chosen_for`].
    #[must_use]
    pub const fn document_shown(&self) -> u64 {
        self.state.showing.sitting().number()
    }

    /// [`Self::attach_chosen`] for the document that was `shown` as the chooser opened
    /// ([`Self::document_shown`]). Where another is in front by now the file goes into neither,
    /// which is said (ADRs 9993, 10011).
    pub fn attach_chosen_for(&mut self, shown: u64, path: &Path, to_page: bool) {
        if shown == self.document_shown() {
            self.attach_chosen(path, to_page);
        } else {
            self.say(attaching::ASKED_OF_ANOTHER);
            self.settle();
        }
    }

    /// "Remove an Attached File…": the names the removal is chosen from, kept for
    /// [`Self::detach_offered`] and their count answered. None is the in-process windows'
    /// sentence, said, and a count of zero (ADR 8494); so is a list the viewer has not given yet, with
    /// the sentence that says so.
    pub fn offer_detach(&mut self) -> usize {
        // The caller waits for the count, so none is given while the viewer answers for another tab.
        let names = OpenedOver::now(self, |window| {
            if window.state.waits_for_its_document() {
                Err(viewer_host::answering::NotYet)
            } else {
                attaching::detachable(&window.state.viewer)
            }
        });
        let Some(names) = names.known() else {
            self.shown.offered_removal = None;
            self.say(NOT_ANSWERED_YET);
            self.settle();
            return 0;
        };
        let count = names.what().len();
        self.shown.offered_removal = (count > 0).then_some(names);
        if count == 0 {
            self.say(attaching::NOTHING_TO_DETACH);
            self.settle();
        }
        count
    }

    /// The name at `index` of what [`Self::offer_detach`] offered.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the names offered.
    pub fn detachable(&self, index: usize) -> Result<&str, Status> {
        self.shown
            .offered_removal
            .as_ref()
            .and_then(|names| names.what().get(index))
            .map(String::as_str)
            .ok_or(Status::OutOfRange)
    }

    /// The file at `index` of what [`Self::offer_detach`] offered, taken out of the document as
    /// `Edit::Detach` — §7.7.4's tree, at the next save §7.5.6's update — and the offer closed.
    /// Where another file is in front by now nothing is removed, which is said.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where nothing is offered, [`Status::OutOfRange`] past the names.
    pub fn detach_offered(&mut self, index: usize) -> Result<(), Status> {
        let offered = self.shown.offered_removal.take().ok_or(Status::NoAnswer)?;
        if index >= offered.what().len() {
            self.shown.offered_removal = Some(offered);
            return Err(Status::OutOfRange);
        }
        let names = offered.take(self, attaching::OFFERED_BY_ANOTHER);
        if let Some(name) = names.as_ref().and_then(|names| names.get(index)) {
            self.dispatch_to_the_shown(attaching::detach(name));
        }
        self.settle();
        Ok(())
    }
}

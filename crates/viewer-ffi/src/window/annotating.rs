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

use std::path::Path;

use pdf_syntax::ObjectId;
use viewer_core::PointerAction;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::{Placed, annotating, attaching};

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

    /// One pointer event outside `e`'s mode, `at` in device pixels of the viewport, offered to the
    /// gesture first: `true` where the gesture took it, so the page never sees it.
    pub(super) fn annotate(&mut self, at: (f32, f32), action: PointerAction) -> bool {
        match self
            .state
            .showing
            .annotating
            .pointer(&self.state.viewer, at, action)
        {
            Placed::Page => false,
            Placed::Taken | Placed::Arranged(_) => true,
            Placed::FreeTextDrawn { command, middle } => {
                self.dispatch(command);
                match annotating::free_text_at(&self.state.viewer, middle) {
                    Some((annotation, text)) => self.owe_the_editor(annotation, text),
                    None => self.say(annotating::NO_FREE_TEXT),
                }
                true
            }
            Placed::Attached(command) => {
                self.dispatch(command);
                true
            }
            Placed::Retype { annotation, text } => {
                self.owe_the_editor(annotation, text);
                true
            }
        }
    }

    /// The editor owed on `annotation`, which says `text` now.
    fn owe_the_editor(&mut self, annotation: ObjectId, text: String) {
        self.shown.typing_into = Some(annotation);
        self.owing.owe(Owed::FreeText(text));
    }

    /// The answer to the editor: what the annotation says next as `Edit::SetFreeText`, or with
    /// `None` the editor closed and nothing sent.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where no editor is owed or up.
    pub fn free_text_typed(&mut self, text: Option<&str>) -> Result<(), Status> {
        let annotation = self.shown.typing_into.take().ok_or(Status::NoAnswer)?;
        if let Some(text) = text {
            self.dispatch(annotating::set_free_text(annotation, text));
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
}

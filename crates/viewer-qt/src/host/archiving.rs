//! ISO 19005's conversion chosen after launch: the six targets and the shipped profiles, in a
//! dialogue the C++ side opens (ADR 1966).
//!
//! What it offers is [`viewer_host::archiving::Choosing`] unchanged — the list `quorra`'s card and
//! the GTK dialogue offer — handed across as words with the two indices it starts on, and what
//! comes back is two indices, which [`NativeWindow::archive_chosen`] turns into the window's choice
//! for its life and a conversion.

use viewer_host::archiving::{CHOOSING, CHOOSING_TITLE, Choosing, NOT_CHOSEN};
use viewer_host::native_window::NativeWindow;

use super::Host;
use crate::asked::AnArchive;

impl Host {
    /// Holds the choice and asks the C++ side for its dialogue: a `QDialog` is a Qt object and
    /// Rust never calls one.
    pub(super) fn offer_the_archive_choice(&mut self, choosing: Choosing) {
        self.archive_choice = Some(choosing);
        self.update.archive_dialogue = true;
        self.say(&format!("{CHOOSING_TITLE}: {CHOOSING}"));
    }

    /// The dialogue the C++ side was asked for.
    #[expect(clippy::unnecessary_box_returns, reason = "the bridge hands it on so")]
    pub(crate) fn an_archive(&self) -> Box<AnArchive> {
        let choosing = self.archive_choice.clone().unwrap_or_default();
        Box::new(AnArchive::of(choosing))
    }

    /// The dialogue was closed: `chosen` where the person took what `choosing` holds.
    pub(crate) fn archive_answer(&mut self, choosing: &AnArchive, chosen: bool) {
        if self.archive_choice.take().is_none() {
            return;
        }
        if chosen {
            self.archive_chosen(choosing.asked());
        } else {
            self.say(NOT_CHOSEN);
        }
    }
}

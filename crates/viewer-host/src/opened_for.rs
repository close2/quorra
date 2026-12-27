//! What a window puts up over the document in front, and acts on later.
//!
//! An editor, a chooser, a menu or a question stands on the screen while the window goes on: a file
//! dropped on it opens in front, a tab is chosen, a script puts another file in the document's place.
//! What the person then answers was asked of the document they were looking at, and an edit names an
//! object by its number or a file by its name, which another document has as well — a copy of the same
//! file has all of them. So whatever acts later than it was opened is held with the file it was opened
//! over ([`OpenedOver`]), and the window asks at the moment it acts whether that file is still the one
//! shown. Where it is not, nothing is done and the window says why, in the words of what was open
//! (ADR 10348).
//!
//! **The file, not the tab and not its name**: a [`Sitting`] is one file's stay in a window, so a tab
//! whose file was replaced in place is another one.

use crate::answering::NotYet;
use crate::native_window::{NativeWindow, Sitting, WindowState};

/// Something opened over the file a window shows, which acts later and on that file only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedOver<T> {
    /// The file.
    sitting: Sitting,
    /// What was opened, or what it is to be done to.
    what: T,
}

impl<T> OpenedOver<Result<T, NotYet>> {
    /// What was opened, over the file it was opened over, or nothing where the viewer had not said yet
    /// what that is.
    #[must_use]
    pub fn known(self) -> Option<OpenedOver<T>> {
        let Self { sitting, what } = self;
        what.ok().map(|what| OpenedOver { sitting, what })
    }
}

impl<T> OpenedOver<T> {
    /// Opens what `what` reads out of the window, over the file shown.
    ///
    /// Where the tab that was chosen still waits for a page's read, the viewer answers for the
    /// document that was left; so the read is taken in first, and what is offered is the shown
    /// file's own.
    pub fn now<W: NativeWindow + ?Sized>(window: &mut W, what: impl FnOnce(&W) -> T) -> Self {
        up_to_the_tab(window);
        Self {
            sitting: window.state().showing.sitting(),
            what: what(window),
        }
    }

    /// The same with `beside` held next to it, such as the text an editor was put up with.
    pub fn with<U>(self, beside: U) -> OpenedOver<(T, U)> {
        OpenedOver {
            sitting: self.sitting,
            what: (self.what, beside),
        }
    }

    /// What was opened.
    pub const fn what(&self) -> &T {
        &self.what
    }

    /// Whether the file it was opened over is the one `state` shows: for what is on the screen to be
    /// kept or taken down, and not for an act, which asks [`Self::still_shown`].
    #[must_use]
    pub fn is_over(&self, state: &WindowState) -> bool {
        self.sitting == state.showing.sitting()
    }

    /// Whether the file it was opened over is the one shown, which has to be asked as it acts and not
    /// before: the tab that was chosen is brought to the viewer's front first, so that the edit that
    /// follows reaches the document this answered for.
    pub fn still_shown<W: NativeWindow + ?Sized>(&self, window: &mut W) -> bool {
        up_to_the_tab(window);
        self.is_over(window.state())
    }

    /// What was opened, where its file is still the one shown; otherwise `gone` is said and nothing is
    /// left to act on.
    pub fn take<W: NativeWindow + ?Sized>(self, window: &mut W, gone: &str) -> Option<T> {
        if self.still_shown(window) {
            Some(self.what)
        } else {
            window.say(gone);
            None
        }
    }
}

/// Brings the document of the tab that was chosen to the viewer's front, where that still waits.
fn up_to_the_tab<W: NativeWindow + ?Sized>(window: &mut W) {
    if window.state().waits_for_its_document() {
        window.catch_up();
    }
}

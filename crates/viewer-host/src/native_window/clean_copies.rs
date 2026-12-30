//! *Save a Clean Copy…* in the windows on [`NativeWindow`] (ADR 11330): the bytes a save handed over go
//! to the worker, and the finished copy to the place the person chose.

use pdf_syntax::FileBytes;

use super::{NativeWindow, WindowState};
use crate::clean::{Choosing, CopyTo};
use crate::message_line::about;

/// The dialogue for the document in front, which says beforehand what will not hold.
pub(super) fn choosing(state: &WindowState) -> Choosing {
    let front = state.documents.focused();
    Choosing::of(
        crate::clean::is_signed(&state.viewer),
        state.kept.lend(front).is_some(),
    )
}

/// Makes the copy `copy` of `bytes`, which a save of the document would have written.
pub(super) fn make(
    window: &mut (impl NativeWindow + ?Sized),
    copy: CopyTo,
    bytes: Result<FileBytes, String>,
) {
    let first = !window.state().looking();
    let document = copy.document;
    let password = window.state().kept.lend(document);
    let started = bytes.and_then(|bytes| {
        window
            .state_mut()
            .cleaner
            .start(copy, bytes, password, None)
    });
    let saying = match started {
        Ok(()) => about::cleaning(),
        Err(why) => about::no_clean_copy(&why),
    };
    window.say(&saying.sentence);
    window.raise(Some(document), saying);
    if first && window.state().looking() {
        window.look_for_answers();
    }
}

/// Stops the copy being made. What is said of it comes with its end.
pub(super) fn stop(window: &mut (impl NativeWindow + ?Sized)) {
    window.state_mut().cleaner.stop();
}

/// Writes the copy that has come, and says what it is.
pub(super) fn look(window: &mut (impl NativeWindow + ?Sized)) {
    let Some(finished) = window.state_mut().cleaner.collect() else {
        return;
    };
    let (document, saying) = (finished.document, crate::clean::landed(&finished));
    // The line that says it is being made has the subject of the one that says it is.
    window
        .state_mut()
        .messages
        .withdraw(Some(document), saying.subject);
    window.say(&format!("{} {}", saying.sentence, saying.longer));
    window.raise(Some(document), saying);
}

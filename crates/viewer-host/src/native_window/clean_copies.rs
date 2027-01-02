//! *Save a Clean Copy…*, and the copies with a password and without one, in the windows on
//! [`NativeWindow`] (ADRs 11330, 11375): the bytes a save handed over go
//! to the worker, and the finished copy to the place the person chose.

use pdf_syntax::FileBytes;

use super::{NativeWindow, WindowState};
use crate::answering::{NOT_ANSWERED_YET, NotYet};
use crate::clean::{Choosing, CopyTo, Copying};
use crate::locked::Told;
use crate::message_line::about;

/// The dialogue for the document in front, which says beforehand what will not hold.
pub(super) fn choosing(state: &WindowState) -> Choosing {
    Choosing::of(
        crate::clean::is_signed(&state.viewer),
        state.kept.holds(state.documents.focused()),
    )
}

/// What the dialogue of a copy with a password or without one says of the document in front, or the
/// reasons why this reader's level does not let it be made (ADR 11373).
///
/// # Errors
///
/// [`NotYet`] where the viewer has not said whether it does.
fn told(state: &WindowState) -> Result<Result<Told, Vec<String>>, NotYet> {
    let allowed = state
        .viewer
        .allowed(pdf_model::restriction::Operation::Modify)?;
    Ok(Told::of(
        crate::clean::is_signed(&state.viewer),
        state.kept.holds(state.documents.focused()),
        allowed,
    ))
}

/// [`told`], or nothing where the copy may not be made, which the window has then said.
pub(crate) fn told_or_said(window: &mut (impl NativeWindow + ?Sized)) -> Option<Told> {
    match told(window.state()) {
        Ok(Ok(told)) => Some(told),
        Err(NotYet) => {
            window.say_why_not(NOT_ANSWERED_YET);
            None
        }
        Ok(Err(why)) => {
            for reason in &why {
                window.say(reason);
            }
            let front = window.state().documents.focused();
            window.raise(Some(front), about::not_allowed(&why));
            None
        }
    }
}

/// Makes the copy `copy` of `bytes`, which a save of the document would have written.
pub(super) fn make(
    window: &mut (impl NativeWindow + ?Sized),
    copy: CopyTo,
    bytes: Result<FileBytes, String>,
) {
    let first = !window.state().looking();
    let document = copy.document;
    let Some(copying) = copy.copying.clone() else {
        return;
    };
    if copying == Copying::Smaller {
        super::smaller::begin(window, document, bytes);
        return;
    }
    if copying == Copying::BlackedOut {
        super::smaller::begin_to_take_out(window, document, bytes);
        return;
    }
    let password = window.state().kept.lend(document);
    let started = bytes.and_then(|bytes| {
        window
            .state_mut()
            .cleaner
            .start(copy, bytes, password, None)
    });
    let saying = match started {
        Ok(()) => about::copy_begun(&copying),
        Err(why) => about::no_copy(&copying, &why),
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
    let (document, (mut saying, written)) = (finished.document, crate::clean::landed(&finished));
    crate::clean::withdraw_the_answered(
        &mut window.state_mut().messages,
        document,
        &finished.copying,
        &saying,
        written.is_some(),
    );
    if let Some(written) = written {
        saying = window.state_mut().endings.ended(document, written, saying);
    }
    window.say(&format!("{} {}", saying.sentence, saying.longer));
    window.raise(Some(document), saying);
}

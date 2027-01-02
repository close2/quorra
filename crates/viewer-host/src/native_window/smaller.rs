//! *Make Smaller…* in the windows on [`NativeWindow`] (ADR 11586): the bytes a save handed over become
//! the dialogue, its answers are looked for on the window's timer, and the file that is chosen goes to
//! the place the person says.

use std::path::Path;

use pdf_syntax::FileBytes;
use viewer_core::{Command, DocumentId};

use super::{NativeWindow, clean_copies};
use crate::clean::{CopyTo, Copying};
use crate::message_line::about;
use crate::smaller::{Did, Making};

/// Opens the dialogue for the document in front: its bytes are asked for as a save would write them, and
/// it is there with them ([`begin`]). Nothing is asked where the document is not to be changed, which has
/// then been said (ADR 11373), and one that is open stays the one there is.
pub(super) fn ask(window: &mut (impl NativeWindow + ?Sized)) {
    if clean_copies::told_or_said(window).is_none() {
        return;
    }
    let state = window.state_mut();
    let document = state.documents.focused();
    if state
        .smaller
        .as_ref()
        .is_some_and(|making| making.document() == document)
    {
        window.show_smaller();
        return;
    }
    state.copy_to = Some(CopyTo {
        document,
        place: std::path::PathBuf::new(),
        copying: Some(Copying::Smaller),
    });
    window.dispatch(Command::Save);
}

/// The dialogue, over `bytes` of `document`, which a save would have written.
pub(super) fn begin(
    window: &mut (impl NativeWindow + ?Sized),
    document: DocumentId,
    bytes: Result<FileBytes, String>,
) {
    if window.state().documents.focused() != document {
        window.say(crate::asker::ASKER_GONE);
        return;
    }
    let bytes = match bytes {
        Ok(bytes) => bytes,
        Err(why) => {
            window.say(&why);
            window.raise(Some(document), about::not_smaller(&why));
            return;
        }
    };
    let Some(told) = clean_copies::told_or_said(window) else {
        return;
    };
    let first = !window.state().looking();
    let state = window.state_mut();
    let password = state.kept.lend(document);
    let making = Making::of(document, told, state.showing.dirty, bytes, password);
    state.smaller = Some(making);
    look(window);
    if first && window.state().looking() {
        window.look_for_answers();
    }
}

/// Looks for an answer, and has what is new shown.
pub(super) fn look(window: &mut (impl NativeWindow + ?Sized)) {
    let state = window.state_mut();
    if state.smaller.as_mut().is_some_and(|it| it.look(|| None)) {
        window.show_smaller();
    }
}

/// Takes in what a person did in the dialogue, and shows what it became.
pub(super) fn did(window: &mut (impl NativeWindow + ?Sized), did: Did) {
    let first = !window.state().looking();
    let state = window.state_mut();
    let Some(making) = &mut state.smaller else {
        return;
    };
    making.did(did);
    let _ = making.look(|| None);
    window.show_smaller();
    if first && window.state().looking() {
        window.look_for_answers();
    }
}

/// Writes the file that is chosen at `place`. One that is written ends the dialogue; one that is not
/// leaves it, for another place.
pub(super) fn save(window: &mut (impl NativeWindow + ?Sized), place: &Path) {
    let state = window.state_mut();
    let Some(making) = &state.smaller else {
        return;
    };
    let (document, (mut saying, written)) = (making.document(), making.saved(place));
    if let Some(written) = written {
        state.smaller = None;
        saying = state.endings.ended(document, written, saying);
    }
    window.show_smaller();
    window.say(&format!("{} {}", saying.sentence, saying.longer));
    window.raise(Some(document), saying);
}

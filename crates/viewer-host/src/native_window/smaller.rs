//! *Make Smaller…*, and the other dialogues of rows, in the windows on [`NativeWindow`] (ADR 11586): the bytes a save handed over become
//! the dialogue, its answers are looked for on the window's timer, and the file that is chosen goes to
//! the place the person says.

use std::path::Path;

use pdf_syntax::FileBytes;
use viewer_core::{Command, DocumentId, Event};

use super::{NativeWindow, clean_copies};
use crate::answering::NOT_ANSWERED_YET;
use crate::archiving::steps::{Of, Steps};
use crate::blackout::{Making, NOTHING_MARKED, TakingOut};
use crate::clean::{CopyTo, Copying};
use crate::message_line::about;
use crate::opened_for::OpenedOver;
use crate::smaller::{self, Did, InRows};

/// Opens the dialogue for the document in front: its bytes are asked for as a save would write them, and
/// it is there with them ([`begin`]). Nothing is asked where the document is not to be changed, which has
/// then been said (ADR 11373), and one that is open stays the one there is.
pub(super) fn ask(window: &mut (impl NativeWindow + ?Sized)) {
    let Some(told) = clean_copies::told_or_said(window) else {
        return;
    };
    let state = window.state_mut();
    let document = state.documents.focused();
    if state
        .smaller
        .as_ref()
        .is_some_and(|up| matches!(up, InRows::Smaller(_)) && up.document() == document)
    {
        window.show_smaller();
        return;
    }
    state.smaller_told = Some(told);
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
    let asked = window.state_mut().smaller_told.take();
    let Some(told) = asked.or_else(|| clean_copies::told_or_said(window)) else {
        return;
    };
    let first = !window.state().looking();
    let state = window.state_mut();
    let password = state.kept.lend(document);
    let making = smaller::Making::of(document, told, state.showing.dirty, bytes, password);
    state.smaller = Some(InRows::Smaller(Box::new(making)));
    look(window);
    if first && window.state().looking() {
        window.look_for_answers();
    }
}

/// What is marked in the document in front, or nothing where that is not known yet, where nothing is, or where
/// the document is not to be changed and this reader's level is to obey that. Each is said.
fn to_take_out(window: &mut (impl NativeWindow + ?Sized)) -> Option<TakingOut> {
    let told = clean_copies::told_or_said(window)?;
    let state = window.state();
    let Ok(marked) = state.viewer.marked_pages(state.documents.focused()) else {
        window.say_why_not(NOT_ANSWERED_YET);
        return None;
    };
    let taking = TakingOut::of(marked, told, &state.showing.path);
    if taking.is_none() {
        window.say_why_not(NOTHING_MARKED);
    }
    taking
}

/// Opens *Take Out What Is Marked…* for the document in front, whose bytes are asked for with the marks in
/// them as a save would write them ([`begin_to_take_out`]).
pub(crate) fn ask_what_to_take_out(window: &mut (impl NativeWindow + ?Sized)) {
    let Some(taking) = to_take_out(window) else {
        return;
    };
    let state = window.state_mut();
    state.taking_out = Some(taking);
    state.copy_to = Some(CopyTo {
        document: state.documents.focused(),
        place: std::path::PathBuf::new(),
        copying: Some(Copying::BlackedOut),
    });
    window.dispatch(Command::Save);
}

/// The dialogue over `bytes` of `document`, which a save would have written.
pub(super) fn begin_to_take_out(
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
            window.raise(Some(document), about::no_copy(&Copying::BlackedOut, &why));
            return;
        }
    };
    let asked = window.state_mut().taking_out.take();
    let Some(taking) = asked.or_else(|| to_take_out(window)) else {
        return;
    };
    let first = !window.state().looking();
    let state = window.state_mut();
    let password = state.kept.lend(document);
    let making = Making::of(document, taking, bytes, password);
    state.smaller = Some(InRows::BlackOut(Box::new(making)));
    look(window);
    if first && window.state().looking() {
        window.look_for_answers();
    }
}

/// Looks for an answer, and has what is new shown.
pub(super) fn look(window: &mut (impl NativeWindow + ?Sized)) {
    let state = window.state_mut();
    if state.smaller.as_mut().is_some_and(|it| it.look(|| None)) {
        show(window);
    }
}

/// Shows the dialogue as it is now. What the three steps hold of the person's is kept with the window, and
/// where the worker is missing they end in the question whether this process may do its work (ADR 4443).
fn show(window: &mut (impl NativeWindow + ?Sized)) {
    let state = window.state_mut();
    let mut without_the_worker = None;
    let mut kept = None;
    if let Some(InRows::Archive(steps)) = &state.smaller {
        kept = steps.kept();
        without_the_worker = steps
            .is_without_the_worker()
            .map(|(bytes, asked)| (steps.document(), bytes, asked));
    }
    if without_the_worker.is_some() {
        state.smaller = None;
    }
    if let Some(kept) = kept {
        // A window that held a choice from its beginning converts to this one from now on (ADR 1985); in any
        // other the key opens the steps again.
        if let Some(held) = &mut state.archive {
            held.clone_from(kept.asked());
        }
        let kept = OpenedOver::now(window, |_| kept);
        window.state_mut().archive_kept = Some(kept);
    }
    window.show_smaller();
    if let Some((document, bytes, asked)) = without_the_worker {
        window.start_archiving(Event::Archiving {
            document,
            bytes,
            asked,
        });
    }
}

/// The three steps of an archive copy for the document in front. Its bytes come with the grant of the level
/// the reader set for it, which is asked first ([`begin_the_steps`]); one that is open stays the one there is.
pub(super) fn ask_for_an_archive(window: &mut (impl NativeWindow + ?Sized)) {
    let state = window.state_mut();
    let document = state.documents.focused();
    if state
        .smaller
        .as_ref()
        .is_some_and(|up| matches!(up, InRows::Archive(_)) && up.document() == document)
    {
        window.show_smaller();
        return;
    }
    let asked = state
        .archive
        .clone()
        .unwrap_or_else(|| crate::archiving::Choosing::new().chosen());
    state.archive_steps_for = Some(document);
    window.dispatch(Command::Archive(asked));
}

/// The three steps over `bytes` of `document`, which its reader's level has granted.
pub(super) fn begin_the_steps(
    window: &mut (impl NativeWindow + ?Sized),
    document: DocumentId,
    bytes: FileBytes,
) {
    if window.state().documents.focused() != document {
        window.say(crate::asker::ASKER_GONE);
        return;
    }
    let first = !window.state().looking();
    let state = window.state_mut();
    let of = Of {
        document,
        bytes,
        password: state.kept.lend(document),
        unsaved: state.showing.dirty,
        path: state.showing.path.clone(),
        is_read_here: matches!(state.viewer, viewer_seat::Seat::Here(_)),
    };
    let kept = state.archive_kept.as_ref().map(|kept| {
        let held = kept.what().clone();
        if kept.is_over(state) {
            held
        } else {
            held.without_the_answers()
        }
    });
    let steps = Steps::of(of, state.archive.as_ref(), kept.as_ref());
    state.smaller = Some(InRows::Archive(Box::new(steps)));
    window.show_smaller();
    if first && window.state().looking() {
        window.look_for_answers();
    }
}

/// The button was pressed that goes on: the next step, or where there is none the place for the file.
pub(super) fn goes(window: &mut (impl NativeWindow + ?Sized)) {
    let first = !window.state().looking();
    let Some(up) = &mut window.state_mut().smaller else {
        return;
    };
    if !up.goes_on() {
        if up.is_ready() {
            let copying = up.copying();
            window.choose_where(copying);
        }
        return;
    }
    let _ = up.look(|| None);
    show(window);
    if first && window.state().looking() {
        window.look_for_answers();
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
    let copied = making.for_the_clipboard();
    show(window);
    if let Some(copied) = copied {
        window.to_clipboard(copied);
    }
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
    let (document, copying) = (making.document(), making.copying());
    let (mut saying, written) = making.saved(place);
    crate::clean::withdraw_the_answered(
        &mut state.messages,
        document,
        &copying,
        &saying,
        written.is_some(),
    );
    if let Some(written) = written {
        state.smaller = None;
        saying = state.endings.ended(document, written, saying);
    }
    window.show_smaller();
    window.say(&format!("{} {}", saying.sentence, saying.longer));
    window.raise(Some(document), saying);
}

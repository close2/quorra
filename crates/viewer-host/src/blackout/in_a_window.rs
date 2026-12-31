//! The marks in a window that holds its viewer: once for the GTK and the Qt window and the C
//! interface's.

use viewer_core::{Command, DocumentId, Edit};

use super::{Act, BlackOut, Here, NO_WORD, NOTHING_MARKED, TakingOut, the_word};
use crate::annotating::the_selected;
use crate::clean::CopyTo;
use crate::list_dialogue::ListOf;
use crate::locked::Told;
use crate::menu::Needs;
use crate::message_line::about;
use crate::native_window::saves::showing;
use crate::native_window::{NativeWindow, WindowState};

/// The place of a copy that was asked for.
type Copy = Option<CopyTo>;

/// `does` with what the window holds of the marks of `document`, or nothing where the document is gone.
fn with<T>(
    state: &mut WindowState,
    document: DocumentId,
    does: impl FnOnce(&mut BlackOut, &mut Here<'_>, &mut Copy) -> T,
) -> Option<T> {
    let mut held = std::mem::take(&mut showing(state, document)?.black_out);
    let name = state.documents.label_of(document);
    let mut here = Here {
        viewer: &mut state.viewer,
        messages: &mut state.messages,
        document,
        name: &name,
    };
    let done = does(&mut held, &mut here, &mut state.copy_to);
    if let Some(showing) = showing(state, document) {
        showing.black_out = held;
    }
    Some(done)
}

/// The line about the marks brought up to the document in front, once a page of it was seen.
pub(crate) fn attend(state: &mut WindowState) {
    if !state.presented || state.waits_for_its_document() {
        return;
    }
    let front = state.documents.focused();
    let _ = with(state, front, |black_out, here, _| black_out.attend(here));
}

/// The searches that run, each looked at: also those of tabs behind.
pub(crate) fn look(state: &mut WindowState) {
    let tabs: Vec<DocumentId> = state.documents.iter().map(|(tab, _)| tab).collect();
    for tab in tabs {
        if showing(state, tab).is_some_and(|showing| showing.black_out.is_looking()) {
            let _ = with(state, tab, |black_out, here, _| black_out.look(here));
        }
    }
}

/// Whether `command` is a save that waits for a word about the marks (ADR 11411).
///
/// A window that shows no line now cannot ask in it: it says the same and saves.
pub(crate) fn holds_a_save<W: NativeWindow + ?Sized>(window: &mut W, command: &Command) -> bool {
    if !matches!(command, Command::Save) {
        return false;
    }
    let asks = window.message_row() > 0 && !window.state().presenting.full_screen();
    let state = window.state_mut();
    let front = state.documents.focused();
    if !asks {
        if state.viewer.marks(front).any() {
            window.say(about::SAVED_WITH_MARKS);
        }
        return false;
    }
    with(state, front, BlackOut::holds_a_save) == Some(true)
}

/// The person said whether the save is made although the marked text stays in the file.
pub(crate) fn save_answered<W: NativeWindow + ?Sized>(window: &mut W, yes: bool) {
    let state = window.state_mut();
    let front = state.documents.focused();
    let goes = with(state, front, |black_out, here, copy| {
        black_out.save_answered(here, copy, yes)
    });
    if goes == Some(true) {
        window.dispatch(Command::Save);
    }
}

/// The person said what becomes of the places that were found.
pub(crate) fn found_answered<W: NativeWindow + ?Sized>(window: &mut W, yes: bool) {
    let state = window.state_mut();
    let front = state.documents.focused();
    let fill = state.showing.annotating.fill();
    let marks = with(state, front, |black_out, here, _| {
        black_out.found_answered(here, fill, yes)
    });
    if let Some(command) = marks.flatten() {
        window.dispatch_to_the_shown(command);
    }
    if window.state().looking() {
        window.look_for_answers();
    }
}

/// The dialogue before what is marked in the document in front is taken out; `None` where nothing is, or
/// where the document is not to be changed and this reader's level is to obey that. Either is said.
fn taking_out<W: NativeWindow + ?Sized>(window: &mut W) -> Option<ListOf> {
    let state = window.state();
    let front = state.documents.focused();
    let told = Told::of(
        crate::clean::is_signed(&state.viewer),
        state.kept.holds(front),
        state
            .viewer
            .allowed(pdf_model::restriction::Operation::Modify),
    );
    let told = match told {
        Ok(told) => told,
        Err(why) => {
            for reason in &why {
                window.say(reason);
            }
            window.raise(Some(front), about::not_allowed(&why));
            return None;
        }
    };
    let taking = TakingOut::of(state.viewer.marked_pages(front), told, &state.showing.path);
    if taking.is_none() {
        window.say_why_not(NOTHING_MARKED);
    }
    taking.map(ListOf::TakeOut)
}

/// One of the commands of the *Edit* menu. The dialogue it asks for, which the window puts up.
#[must_use]
pub fn act<W: NativeWindow + ?Sized>(window: &mut W, act: Act) -> Option<ListOf> {
    let state = window.state_mut();
    match act {
        Act::Mark => {
            let annotating = &mut state.showing.annotating;
            if Needs::words_are_marked(&state.viewer) {
                for command in the_selected(annotating.fill()) {
                    window.dispatch_to_the_shown(command);
                }
            } else {
                let said = annotating.toggle_black_out();
                window.say(said);
            }
        }
        Act::EveryPlace => {
            let Some(word) = the_word(&state.viewer, &state.needle) else {
                window.say(NO_WORD);
                return None;
            };
            let front = state.documents.focused();
            let _ = with(state, front, |black_out, here, _| {
                black_out.look_for(here, &word);
            });
            window.look_for_answers();
        }
        Act::TakeOut => return taking_out(window),
        Act::Discard => {
            window.dispatch_to_the_shown(Command::Edit(Edit::DiscardRedactions));
        }
        Act::Fill(fill) => state.showing.annotating.fill_with(fill),
    }
    None
}

//! Closing over work that is in no file: asked once, here, for every native window (ADR 10054).
//!
//! `viewer_core::Event::Dirty` says a document differs from its file, and "what a host does with it
//! is mark a window and ask before closing". The decision is every window's and is made here over
//! every open tab, the parked ones included; the question goes through [`NativeWindow::ask`], the
//! one place a host supplies its dialogue; and what a close *is* stays the toolkit's
//! ([`NativeWindow::close_unasked`]).
//!
//! An edit that waits for a page's read has raised no such event yet, so the queue is asked beside it
//! ([`crate::loading::documents_with_an_edit`], ADRs 10181, 10262), and so is a viewer behind a pipe,
//! which may not have answered the edit it was sent ([`viewer_seat::Seat::changes_are_owed`]).

use std::collections::VecDeque;

use viewer_core::DocumentId;

use super::{Asked, NativeWindow};
use crate::unsaved::{self, Closing};

/// [`NativeWindow::may_close`].
pub(super) fn may_close<W: NativeWindow + ?Sized>(window: &mut W, closing: Closing) -> bool {
    let document = window.state().documents.focused();
    let Some((subject, words)) = unsaved::question(
        closing,
        &unsaved_in(window, closing),
        &marked_in(window, closing),
    ) else {
        super::unsaved_changes::closes(window.state_mut(), closing);
        return true;
    };
    if window.state().close_asked {
        window.say(unsaved::ASKED);
        return false;
    }
    // Table 29's full screen shows no other window, so a question put in it would wait for the
    // presentation to end, and a person who asked to close has ended it.
    if window.state().presenting.full_screen() {
        window.stop_presenting();
    }
    window.state_mut().close_asked = true;
    window.ask(
        Asked::Close {
            closing,
            document,
            subject,
        },
        &words,
    );
    false
}

/// The answer: a yes closes what was asked about, and a `no` leaves it open and says so.
pub(super) fn answered<W: NativeWindow + ?Sized>(
    window: &mut W,
    closing: Closing,
    document: DocumentId,
    proceed: bool,
) {
    window.state_mut().close_asked = false;
    if !proceed {
        window.say(unsaved::STAYS);
        return;
    }
    if closing == Closing::Tab && window.state().documents.focused() != document {
        // Another tab took the front while the question stood: the one asked about is closed, and
        // nothing is where it has closed meanwhile.
        if window.state().documents.index_of(document).is_none() {
            window.say(crate::asker::ASKER_GONE);
            return;
        }
        let mut queue = VecDeque::new();
        window.bring_to_front(document, &mut queue);
        window.drain(queue);
    }
    super::unsaved_changes::closes(window.state_mut(), closing);
    window.close_unasked(closing);
}

/// The names of the documents `closing` closes in which the person marked places to be blacked out, in the
/// strip's order: whether they were saved or not, what is under the marks is still there.
fn marked_in<W: NativeWindow + ?Sized>(window: &mut W, closing: Closing) -> Vec<String> {
    let state = window.state_mut();
    let front = state.documents.focused();
    let open: Vec<_> = state
        .documents
        .iter()
        .map(|(id, label)| (id, label.to_owned()))
        .collect();
    open.into_iter()
        .filter(|(id, _)| {
            (*id == front || closing == Closing::Window)
                && super::saves::showing(state, *id)
                    .is_some_and(|showing| showing.black_out.marks().mine > 0)
        })
        .map(|(_, label)| label)
        .collect()
}

/// The names of the documents `closing` would take unsaved work from, in the strip's order.
fn unsaved_in<W: NativeWindow + ?Sized>(window: &mut W, closing: Closing) -> Vec<String> {
    let state = window.state_mut();
    let front = state.documents.focused();
    let waited_for = crate::loading::documents_with_an_edit(&state.behind_the_turn, &state.viewer);
    let open: Vec<_> = state
        .documents
        .iter()
        .map(|(id, label)| (id, label.to_owned()))
        .collect();
    open.into_iter()
        .filter(|(id, _)| {
            if (*id == front || closing == Closing::Window) && state.viewer.changes_are_owed(*id) {
                return true;
            }
            if *id == front {
                state.showing.dirty || waited_for.contains(id)
            } else {
                closing == Closing::Window
                    && (waited_for.contains(id)
                        || state
                            .documents
                            .parked_mut(*id)
                            .is_some_and(|parked| parked.dirty))
            }
        })
        .map(|(_, label)| label)
        .collect()
}

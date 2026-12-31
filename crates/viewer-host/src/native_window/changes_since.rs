//! What was changed after a signature, looked for beside a window on [`super::WindowState`] (ADRs 11435 and
//! 11463): when it is asked for, and what comes of an answer.

use viewer_core::DocumentId;

use super::NativeWindow;

/// Has `document` compared with what was signed, once: its signatures were just checked, which is after
/// its first page was seen.
pub(super) fn ask(window: &mut (impl NativeWindow + ?Sized), document: DocumentId) {
    if !window.shows_the_strip() {
        return;
    }
    let state = window.state_mut();
    let password = state.kept.lend(document);
    state
        .signed_changes
        .ask(&state.viewer, document, password, None);
    begun(window);
}

/// Has `saved`, which `document` was just saved as, compared with what was signed. It is put together only
/// where somebody signed the document.
pub(super) fn ask_of_the_saved(
    window: &mut (impl NativeWindow + ?Sized),
    document: DocumentId,
    saved: impl FnOnce() -> Result<pdf_syntax::FileBytes, String>,
) {
    if !window.shows_the_strip() || !window.state().viewer.was_signed(document) {
        return;
    }
    // A save that cannot be put together was refused before it was written, and that was said.
    let Ok(saved) = saved() else {
        return;
    };
    let state = window.state_mut();
    let password = state.kept.lend(document);
    state
        .signed_changes
        .ask_of_the_saved(&state.viewer, document, saved, password, None);
    begun(window);
}

/// Has the window's own timer look for the answers, where some are to come.
fn begun(window: &mut (impl NativeWindow + ?Sized)) {
    if window.state().signed_changes.interval().is_some() {
        window.look_for_answers();
    }
}

/// Takes in what was found, says it above the page, and has the strip drawn again.
pub(super) fn look(window: &mut (impl NativeWindow + ?Sized)) {
    let found = window.state_mut().signed_changes.collect();
    if found.is_empty() {
        return;
    }
    let state = window.state_mut();
    for document in found {
        crate::signed_changes::say(
            &state.signed_changes,
            &state.viewer,
            &mut state.messages,
            document,
            &state.documents.label_of(document),
        );
        if let Some(why) = state.signed_changes.why_ended(document) {
            state.trace.say(
                crate::trace::Topic::Events,
                format_args!("the comparison with what was signed ended: {why}"),
            );
        }
    }
    window.repaint();
}

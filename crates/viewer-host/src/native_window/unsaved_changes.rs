//! The list of what a person changed and has not saved (ADR 10983), for the windows on
//! [`NativeWindow`]: when it is written, and what becomes of one that was left behind.
//!
//! What is recorded is what goes through [`NativeWindow::through_the_viewer`], the one way a
//! person's command takes to the viewer in every such window.

use viewer_core::{Command, DocumentId, Event};

use super::{NativeWindow, WindowState, hearing, saves};
use crate::keeping::OnItsWay;
use crate::left_unsaved::{Fits, Source};
use crate::message_line::{Subject, about};
use crate::unsaved::Closing;

/// `command` goes to the viewer: recorded, where the window has somewhere to keep it.
pub(super) fn goes(state: &mut WindowState, command: &Command) -> Option<OnItsWay> {
    state.shelf.as_ref()?;
    let document = match command {
        Command::Written { document, .. } => *document,
        _ => state.documents.focused(),
    };
    let window = state.extent;
    let levels = state.restrictions.window();
    let showing = if state.documents.focused() == document {
        &mut state.showing
    } else {
        state.documents.parked_mut(document)?
    };
    showing
        .keeping
        .goes(command, &state.viewer, window.as_ref(), levels)
}

/// What came of it, `events` the window has not acted on yet. What the document asks for while
/// changes are made again is taken out of them: it was asked for when they were first made.
///
/// Of a viewer that answers later, what came of it is [`heard`].
pub(super) fn came(
    window: &mut (impl NativeWindow + ?Sized),
    recorded: Option<OnItsWay>,
    events: &mut Vec<Event>,
) {
    let state = window.state_mut();
    if state.viewer.waits() {
        let front = state.documents.focused();
        if let Some(recorded) = recorded {
            state.to_hear.records(front, recorded);
        }
        return;
    }
    settle(window, recorded, events);
}

/// The viewer was heard, and said `events`: what was recorded of the commands that caused them is settled
/// where it has now answered every one it was sent.
pub(super) fn heard(
    window: &mut (impl NativeWindow + ?Sized),
    settled: bool,
    events: &mut Vec<Event>,
) {
    let recorded = if settled {
        hearing::recorded_of(window.state_mut())
    } else {
        Vec::new()
    };
    let front = window.state().documents.focused();
    for (document, recorded) in recorded {
        let state = window.state_mut();
        if document == front {
            state.showing.keeping.came(&recorded, events, &state.viewer);
        } else if let Some(parked) = state.documents.parked_mut(document) {
            parked.keeping.came(&recorded, events, &state.viewer);
        }
    }
    settle(window, None, events);
}

/// [`came`], once it is known.
fn settle(
    window: &mut (impl NativeWindow + ?Sized),
    recorded: Option<OnItsWay>,
    events: &mut Vec<Event>,
) {
    let first = !window.state().looking();
    let state = window.state_mut();
    if state.shelf.is_none() {
        return;
    }
    let front = state.documents.focused();
    if state.showing.keeping.is_putting_back() {
        events.retain(|event| !state.showing.keeping.passes_over(event));
        return;
    }
    if events
        .iter()
        .any(|event| matches!(event, Event::Opened { document, .. } if *document == front))
    {
        state.showing.keeping.another_file();
    } else if let Some(recorded) = recorded {
        state.showing.keeping.came(&recorded, events, &state.viewer);
    }
    if first && window.state().looking() {
        window.look_for_answers();
    }
}

/// When the window looks here again.
pub(super) fn interval(state: &WindowState) -> Option<std::time::Duration> {
    state.shelf.as_ref()?;
    std::iter::once(&state.showing)
        .chain(state.documents.every_parked())
        .filter_map(|showing| showing.keeping.interval())
        .min()
}

/// The look: the lists that are due are written, and what a thread found is offered.
pub(super) fn look(window: &mut (impl NativeWindow + ?Sized)) {
    let Some(shelf) = window.state().shelf.clone() else {
        return;
    };
    let tabs: Vec<DocumentId> = window
        .state()
        .documents
        .iter()
        .map(|(document, _)| document)
        .collect();
    for document in tabs {
        let state = window.state_mut();
        let locked = state.kept.lend(document).is_some();
        let file = state.viewer.file_of(document);
        let Some(showing) = saves::showing(state, document) else {
            continue;
        };
        let path = showing.path.clone();
        let said = showing.keeping.look(&shelf, |stands| {
            Some(Source {
                path,
                file: file.filter(is_on_disk)?,
                stands,
                locked,
            })
        });
        if let Some(saying) = said {
            window.raise(Some(document), saying);
        }
    }
    let state = window.state();
    if state.showing.keeping.is_wanted_back() && state.turning.is_none() {
        put_back(window);
    }
}

/// Whether `file` is one on disk: what came out of another document has no place a list could be
/// found by again.
fn is_on_disk(file: &pdf_syntax::FileBytes) -> bool {
    file.metadata().is_ok_and(|found| found.is_some())
}

/// Page one of the document in front is up: whether an earlier sitting left a list for it.
pub(super) fn first_page_is_up(window: &mut (impl NativeWindow + ?Sized)) {
    super::settings::read_the_rest(window);
    let first = !window.state().looking();
    let state = window.state_mut();
    let Some(shelf) = state.shelf.clone() else {
        return;
    };
    let front = state.documents.focused();
    let (viewer, kept) = (&state.viewer, &state.kept);
    let path = state.showing.path.clone();
    state.showing.keeping.first_page_is_up(&shelf, || {
        Some(Source {
            path,
            file: viewer.file_of(front).filter(is_on_disk)?,
            stands: None,
            locked: kept.lend(front).is_some(),
        })
    });
    if first && window.state().looking() {
        window.look_for_answers();
    }
}

/// The person wants them back. A document that was changed meanwhile has those changes taken back
/// first: the ones offered begin where it was opened (ADR 11293).
pub(super) fn wanted_back(window: &mut (impl NativeWindow + ?Sized)) {
    let front = window.state().documents.focused();
    if window.state().showing.dirty || crate::keeping::is_changed(&window.state().viewer, front) {
        window.raise(Some(front), about::undo_first());
        return;
    }
    let first = !window.state().looking();
    window.state_mut().showing.keeping.wants_them_back();
    if window.state().turning.is_none() {
        put_back(window);
    } else if first {
        window.look_for_answers();
    }
}

/// Puts them back: the document as it was before a save into its file, where there was one, and then
/// each change as it was made.
fn put_back(window: &mut (impl NativeWindow + ?Sized)) {
    let state = window.state_mut();
    let front = state.documents.focused();
    let Some((list, fits)) = state.showing.keeping.take_back() else {
        return;
    };
    state.messages.withdraw(Some(front), Subject::LeftUnsaved);
    let hides = list.hides_words();
    let saved = matches!(fits, Fits::AsSaved(_));
    if let Fits::AsSaved(stands) = fits {
        // The bytes the changes were made in are the beginning of the file.
        let before = state
            .viewer
            .file_of(front)
            .and_then(|file| file.prefix(stands.parts()[0].length).ok());
        let Some(before) = before else { return };
        state.showing.keeping.opens_again();
        state.showing.keeping.stands = Some(stands);
        state.showing.bytes = before.clone();
        let password = state.kept.lend(front);
        let view = state.viewer.query(viewer_core::Query::View);
        let back = match view {
            viewer_core::Answer::View(view) => Some(Command::View(view)),
            _ => None,
        };
        let open = Command::Open {
            id: front,
            bytes: before,
            password,
            fragment: None,
        };
        window.drain([Some(open), back].into_iter().flatten().collect());
    }
    let state = window.state_mut();
    let (extent, levels) = (state.extent, state.restrictions.window());
    let around = (&state.viewer, extent.as_ref(), levels);
    let commands = state.showing.keeping.puts_back(list, saved, front, around);
    window.drain(commands);
    let state = window.state_mut();
    if state.viewer.waits() {
        state.to_hear.puts_back(hides);
    } else {
        are_back(window, hides);
    }
}

/// The changes of an earlier sitting are in the document, `hides` saying whether some of their words are
/// to be typed again.
pub(super) fn are_back(window: &mut (impl NativeWindow + ?Sized), hides: bool) {
    let front = window.state().documents.focused();
    let first = !window.state().looking();
    window.state_mut().showing.keeping.is_put_back();
    window.say(crate::left_unsaved::ARE_BACK);
    if hides {
        window.raise(Some(front), about::type_it_again());
    }
    if first && window.state().looking() {
        window.look_for_answers();
    }
}

/// The person wants none of them.
pub(super) fn thrown_away(window: &mut (impl NativeWindow + ?Sized)) {
    let state = window.state_mut();
    let front = state.documents.focused();
    state.showing.keeping.throw_away();
    state.messages.withdraw(Some(front), Subject::LeftUnsaved);
}

/// The person wants what they change in a document with a password written down.
pub(super) fn kept_anyway(window: &mut (impl NativeWindow + ?Sized)) {
    let first = !window.state().looking();
    let state = window.state_mut();
    let front = state.documents.focused();
    state.showing.keeping.keep_anyway();
    state.messages.withdraw(Some(front), Subject::NotKept);
    if first {
        window.look_for_answers();
    }
}

/// `closing` goes ahead: nothing that closes is unsaved, or the person wants it so.
pub(super) fn closes(state: &mut WindowState, closing: Closing) {
    super::remembering::closes(state, closing);
    state.showing.keeping.closes();
    if closing == Closing::Window {
        for parked in state.documents.every_parked_mut() {
            parked.keeping.closes();
        }
    }
}

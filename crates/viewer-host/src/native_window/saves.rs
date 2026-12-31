//! Where a save of a document goes, and what is said of it: ADRs 11288 to 11290 for the windows on
//! [`NativeWindow`]; and what is asked before one goes to paper (ADR 11491).

use std::path::PathBuf;

use viewer_core::{Appended, Command, DocumentId, Printing, SaveNumber};

use super::NativeWindow;
use crate::kept_settings::Value;
use crate::message_line::{Subject, about};
use crate::saving::{Landed, SaveTo, Whither, copied_with_an_update, save_update};

/// Whether `command` is a save that has to wait, because nobody has said yet where saves go: then
/// the question stands in the line, and its answer makes the save.
///
/// A window without the line has nothing to ask with, and its saves go beside the document. So does what
/// has no file of its own to be written into, and a copy goes where the person said.
pub(super) fn asks_where(window: &mut (impl NativeWindow + ?Sized), command: &Command) -> bool {
    if !matches!(command, Command::Save) || window.message_row() == 0 {
        return false;
    }
    super::settings::read_the_rest(window);
    let state = window.state_mut();
    let front = state.documents.focused();
    let file = state.viewer.file_of(front);
    if state.copy_to.is_some()
        || state.presenting.full_screen()
        || !crate::keeping::asks_where(state.look.save, state.showing.dirty, file.as_ref())
    {
        return false;
    }
    state.save_held_for = Some(state.asker(front));
    window.raise(Some(front), about::where_to_save());
    true
}

/// Whether `command` begins a print that has to wait, because the document is not what was signed any
/// more: then the line says so, and an answer prints it or shows what was signed (ADR 11491).
///
/// Full screen has no line, and a window without one nothing to ask with.
pub(super) fn is_not_what_was_signed(
    window: &mut (impl NativeWindow + ?Sized),
    command: &Command,
) -> bool {
    let Command::Print(Printing::Start(sheet)) = command else {
        return false;
    };
    if window.message_row() == 0 || window.state().presenting.full_screen() {
        return false;
    }
    let state = window.state_mut();
    let front = state.documents.focused();
    let Some(question) = state.on_paper.asks(&state.viewer, front, *sheet) else {
        return false;
    };
    window.raise(Some(front), question);
    true
}

/// The person said that the document is printed as it is: the print that waited is begun.
pub(super) fn print_as_it_is(window: &mut (impl NativeWindow + ?Sized)) {
    let state = window.state_mut();
    let front = state.documents.focused();
    state.messages.withdraw(Some(front), Subject::OnPaper);
    if let Some(sheet) = state.on_paper.goes_as_it_is(front) {
        window.dispatch(Command::Print(Printing::Start(sheet)));
    }
}

/// The person said where saves go: kept, and the save that asked is made.
pub(super) fn goes(window: &mut (impl NativeWindow + ?Sized), to: SaveTo) {
    let state = window.state_mut();
    state.look.save = to;
    let front = state.documents.focused();
    state.messages.withdraw(Some(front), Subject::WhereToSave);
    window.keep(Value::Save(to));
    window.make_the_held_save();
}

/// Whether `notes` say of `document` that there was nothing to save, while the save is the first step of
/// a clean copy: that one has something to write all the same.
pub(super) fn is_only_the_first_step(
    state: &super::WindowState,
    document: DocumentId,
    notes: &[String],
) -> bool {
    notes == [viewer_core::NOTHING_TO_SAVE]
        && state
            .copy_to
            .as_ref()
            .is_some_and(|copy| copy.document == document && copy.copying.is_some())
}

/// Writes `update` of `document`, whose own file is at `path`: into it, beside it, or as the copy
/// that was asked for.
pub(super) fn written(
    window: &mut (impl NativeWindow + ?Sized),
    (document, save): (DocumentId, SaveNumber),
    path: &std::path::Path,
    update: &Appended,
) {
    let Some(original) = window.state().viewer.file_of(document) else {
        window.written((document, save), Err(crate::asker::ASKER_GONE.to_owned()));
        return;
    };
    if let Some(copy) = window.copy_place(document) {
        if copy.copying.is_some() {
            let whole = crate::saving::with_an_update(&original, update);
            super::clean_copies::make(window, copy, whole);
            return;
        }
        let said = copied_with_an_update(&copy.place, &original, update);
        window.written((document, save), said);
        return;
    }
    let state = window.state_mut();
    let to = state.look.save;
    state
        .messages
        .withdraw(Some(document), Subject::WhereToSave);
    let stands = showing(state, document).and_then(|showing| showing.keeping.stands.clone());
    match save_update(path, &original, update, to, stands.as_ref()) {
        Ok(landed) => {
            window.dispatch(Command::Written { document, save });
            on_the_disk(window, document, landed);
            super::changes_since::ask_of_the_saved(window, document, || {
                crate::saving::with_an_update(&original, update)
            });
        }
        Err(refusal) => window.written((document, save), Err(refusal)),
    }
}

/// A save that is on the disk: said, and kept in mind for the next one.
fn on_the_disk(window: &mut (impl NativeWindow + ?Sized), document: DocumentId, landed: Landed) {
    window.raise(Some(document), about::landed(&landed));
    window.say(&landed.sentence());
    say_what_is_still_there(window, document);
    if landed.whither == Whither::Into
        && let Some(showing) = showing(window.state_mut(), document)
    {
        showing.keeping.stands = landed.stands;
    }
}

/// After a save: that what was changed or taken away is still in the file, until the person wants
/// no more word of it (ADR 11290).
pub(super) fn say_what_is_still_there(
    window: &mut (impl NativeWindow + ?Sized),
    document: DocumentId,
) {
    let state = window.state();
    if !state.look.earlier_text_known
        && window.message_row() > 0
        && crate::past::leaves_earlier_text(&state.viewer.past(document))
    {
        window
            .state_mut()
            .messages
            .withdraw(Some(document), Subject::Saved);
        window.raise(Some(document), about::earlier_text());
    }
}

/// What the window holds of `document`, in front or parked.
pub(crate) fn showing(
    state: &mut super::WindowState,
    document: DocumentId,
) -> Option<&mut super::Showing> {
    if state.documents.focused() == document {
        Some(&mut state.showing)
    } else {
        state.documents.parked_mut(document)
    }
}

/// What the dialogue of *Save a Copy…* is called for `document`, whose file is at `path`, and where and
/// with which name it starts. A document shown as it once was is saved as exactly that (ADR 11506).
#[must_use]
pub fn copy_asks(
    viewer: &viewer_core::Viewer,
    document: DocumentId,
    path: &std::path::Path,
) -> (&'static str, (Option<PathBuf>, String)) {
    let (directory, name) = copy_begins(path);
    if viewer.as_it_was(document).is_some() {
        let name = crate::documents::as_it_was_once(path);
        (VERSION_TITLE, (directory, name))
    } else {
        (COPY_TITLE, (directory, name))
    }
}

/// The name a dialogue for a copy starts with, and the directory it opens in: beside the document
/// and not the document itself, so that a person who only agrees does not aim at it.
#[must_use]
pub fn copy_begins(path: &std::path::Path) -> (Option<PathBuf>, String) {
    let directory = path
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .map(std::path::Path::to_owned);
    (
        directory,
        crate::saving::named_after(path, ".edited.pdf").unwrap_or_default(),
    )
}

/// The title of that dialogue over a document as it once was.
pub const VERSION_TITLE: &str = "Save this version of the document";

/// The title of that dialogue.
pub const COPY_TITLE: &str = "Save a copy of this document";

/// What is said where another document took the front while that dialogue was up.
pub const COPY_OF_ANOTHER: &str = "Another document is in front by now, so no copy was written.";

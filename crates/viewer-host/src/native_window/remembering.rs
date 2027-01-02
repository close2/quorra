//! The files a person opened ([`crate::remembered`]), for the windows on [`NativeWindow`]: when each is
//! written down, what is asked, and what the commands about them do.

use std::path::PathBuf;

use viewer_core::{Command, DocumentId, PageTarget};

use super::{NativeWindow, WindowState, saves};
use crate::kept_settings::Value;
use crate::list_dialogue::{ListAnswer, ListOf};
use crate::message_line::{Subject, about};
use crate::remembered::{self, Place, Remember, Sum, Wants};
use crate::unsaved::Closing;

/// What this program does with the list of files the desktop itself keeps (ADR 11406).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnTheDesktop {
    /// A person who wants their files remembered opened this one.
    Opened(PathBuf),
    /// These are to be gone from it.
    Forgotten(Vec<PathBuf>),
}

/// Where `document` lies, where it is a file on the disk and nothing that came out of another one, nor
/// an earlier state.
fn on_disk(state: &mut WindowState, document: DocumentId) -> Option<PathBuf> {
    let file = state.viewer.file_of(document)?;
    file.metadata().ok().flatten()?;
    let path = saves::showing(state, document)?.path.clone();
    path.is_absolute()
        .then(|| path.clone())
        .or_else(|| std::path::absolute(path).ok())
}

fn sum_of(state: &WindowState, document: DocumentId) -> Option<Sum> {
    remembered::sum(&state.viewer.identifier_of(document)?)
}

/// Page one of the document in front is up.
pub(super) fn first_page_is_up(window: &mut (impl NativeWindow + ?Sized)) {
    let has_a_line = window.message_row() > 0;
    let state = window.state_mut();
    let front = state.documents.focused();
    let Some((page, pages)) = state.viewer.page_of(front) else {
        return;
    };
    let Some(path) = on_disk(state, front) else {
        return;
    };
    let sum = sum_of(state, front);
    let remember = state.look.remember;
    let is_new = !state.files.knows(front);
    let seen = state.files.seen(front, &path, page, remember, || sum);
    // A page that a link or a command named is the one the person wants.
    let named = state.showing.fragment.is_some() || page > 0;
    let stopped = seen.stopped.filter(|at| !named && *at < pages);
    let writes = is_new && state.files.writes(remember);
    if has_a_line && seen.asks {
        window.raise(Some(front), about::remember_files());
    }
    if let Some(stopped) = stopped {
        window.raise(Some(front), about::stopped_at(stopped));
    }
    if writes {
        window.on_the_desktop(OnTheDesktop::Opened(path));
    }
    // One may have opened behind it before its page was up.
    let tabs: Vec<DocumentId> = window
        .state()
        .documents
        .iter()
        .map(|(document, _)| document)
        .collect();
    for tab in tabs {
        opened(window, tab);
    }
    pictures(window.state_mut());
    // Its signatures may have been checked before its page was up.
    window.use_kept_answers(front);
    say_what_went_wrong(window);
}

/// A document opened that may stay behind the one in front. Nothing before the first page of the
/// window's first document is up.
pub(super) fn opened(window: &mut (impl NativeWindow + ?Sized), document: DocumentId) {
    let state = window.state_mut();
    if !state.files.is_begun() || state.files.knows(document) {
        return;
    }
    let Some(path) = on_disk(state, document) else {
        return;
    };
    let sum = sum_of(state, document);
    let remember = state.look.remember;
    state.files.arrived(document, &path, remember, sum);
    pictures(state);
    if state.files.writes(remember) {
        window.on_the_desktop(OnTheDesktop::Opened(path));
    }
}

/// Has the small pictures drawn that the window without a document shows.
fn pictures(state: &mut WindowState) {
    let tabs = state.documents.iter().map(|(tab, _)| tab);
    state
        .files
        .picture(&state.viewer, tabs, state.look.remember);
}

/// `document` shows `page`, from zero.
pub(super) fn turned(state: &mut WindowState, document: DocumentId, page: usize) {
    let remember = state.look.remember;
    if state.files.turned(document, page, remember) {
        state.messages.withdraw(Some(document), Subject::StoppedAt);
    }
}

/// `closing` goes ahead.
pub(super) fn closes(state: &mut WindowState, closing: Closing) {
    let remember = state.look.remember;
    // The last tab goes with its window, whose files are what was open the last time.
    if closing == Closing::Tab && state.documents.len() > 1 {
        state.files.tab_closed(state.documents.focused(), remember);
    } else {
        state.files.window_closed();
    }
}

/// The person answered whether files are to be remembered, or moved the switch.
pub(super) fn remember(window: &mut (impl NativeWindow + ?Sized), on: bool) {
    let remember = if on { Remember::On } else { Remember::Off };
    stands(window, remember);
    window.keep(Value::RememberFiles(remember));
    let front = window.state().documents.focused();
    window.raise(Some(front), about::remembers(on));
}

/// Whether files are remembered is `remember` from now on, wherever the word comes from: the command,
/// the dialogue of settings, the file of settings or another window.
pub(super) fn stands(window: &mut (impl NativeWindow + ?Sized), remember: Remember) {
    let state = window.state_mut();
    if state.look.remember == remember {
        return;
    }
    state.look.remember = remember;
    let tabs: Vec<DocumentId> = state.documents.iter().map(|(tab, _)| tab).collect();
    for tab in tabs {
        state.messages.withdraw(Some(tab), Subject::RememberFiles);
    }
    let open = if remember == Remember::On {
        let open = state.files.begins();
        pictures(state);
        open
    } else {
        state.files.ends();
        Vec::new()
    };
    for path in open {
        window.on_the_desktop(OnTheDesktop::Opened(path));
    }
    // What another window kept is read from now on here too.
    let front = window.state().documents.focused();
    window.use_kept_answers(front);
    say_what_went_wrong(window);
}

/// Goes to the page the person stopped at.
pub(super) fn go_there(window: &mut (impl NativeWindow + ?Sized), page: usize) {
    let state = window.state_mut();
    let front = state.documents.focused();
    state.messages.withdraw(Some(front), Subject::StoppedAt);
    window.dispatch(Command::GoTo(PageTarget::Index(page)));
    // To look at something on the page is to read it.
    crate::page_grid::give(window, false);
}

/// [`NativeWindow::remembered`].
pub(super) fn wanted(window: &mut (impl NativeWindow + ?Sized), wants: Wants) -> Option<ListOf> {
    let state = window.state_mut();
    let front = state.documents.focused();
    let kept = state.look.remember;
    match wants {
        Wants::List => {
            let listed = state.files.listed(kept);
            say_what_went_wrong(window);
            if listed.is_empty() {
                window.raise(Some(front), about::of_the_files(remembered::NOTHING_LISTED));
                return None;
            }
            return Some(ListOf::Recent(listed));
        }
        Wants::ReopenTab => {
            let closed = state.files.reopen();
            open(window, closed.into_iter().collect());
        }
        Wants::LastTime => {
            let places = state.files.last_time(kept);
            say_what_went_wrong(window);
            if places.is_empty() {
                window.raise(
                    Some(front),
                    about::of_the_files(remembered::NOTHING_WAS_OPEN),
                );
            }
            open(window, places);
        }
        Wants::Remember => remember(window, kept != Remember::On),
        Wants::ForgetThis => {
            if let Some(path) = on_disk(window.state_mut(), front) {
                forget(window, path);
            } else {
                window.raise(Some(front), about::of_the_files(remembered::NO_FILE));
            }
        }
        Wants::ForgetAll => {
            let every = state.files.every_place();
            let said = state.files.forget_all();
            window.on_the_desktop(OnTheDesktop::Forgotten(every));
            window.raise(Some(front), about::of_the_files(&said));
        }
    }
    None
}

fn forget(window: &mut (impl NativeWindow + ?Sized), path: PathBuf) {
    let state = window.state_mut();
    let front = state.documents.focused();
    let said = state.files.forget(&path);
    state.messages.withdraw(Some(front), Subject::StoppedAt);
    window.on_the_desktop(OnTheDesktop::Forgotten(vec![path]));
    window.raise(Some(front), about::of_the_files(&said));
}

/// [`NativeWindow::recent_chosen`].
pub(super) fn chosen(
    window: &mut (impl NativeWindow + ?Sized),
    listed: &[remembered::Listed],
    answer: &ListAnswer,
) {
    let Some(row) = listed.get(answer.row) else {
        return;
    };
    let path = row.path.clone();
    if answer.other {
        forget(window, path);
    } else {
        open_one(window, path);
    }
}

/// Opens the file at `path`. Its page is offered once it is up, as for a file opened in any other way.
pub(super) fn open_one(window: &mut (impl NativeWindow + ?Sized), path: PathBuf) {
    open(window, vec![Place { path, page: 0 }]);
}

/// Opens `places` as tabs, the first of them in front.
fn open(window: &mut (impl NativeWindow + ?Sized), places: Vec<Place>) {
    if places.is_empty() {
        return;
    }
    for (index, place) in places.into_iter().enumerate() {
        window.state_mut().arrivals.wait(place.named(), index > 0);
    }
    window.later_open_the_next();
}

fn say_what_went_wrong(window: &mut (impl NativeWindow + ?Sized)) {
    if let Some(wrong) = window.state_mut().files.trouble() {
        window.tell(&wrong);
    }
}

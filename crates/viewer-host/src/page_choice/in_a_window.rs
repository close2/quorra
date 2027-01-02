//! Choosing pages in a window that has a [`WindowState`]: the commands of *Choose Pages* and what becomes of
//! the choice as the document goes on.

use std::time::Duration;

use viewer_core::DocumentId;
use viewer_seat::Seat;

use super::looking::{LookFor, Looking};
use super::{Came, PageChoice, PagesByName, Rows, WhichOnes};
use crate::answering::NotYet;
use crate::keys::{Key, Modifiers};
use crate::list_dialogue::{ListAnswer, ListOf};
use crate::native_window::{NativeWindow, WindowState};

/// What is said where the pages could not be looked at.
pub const NOT_LOOKED_AT: &str = "The pages could not be looked at. Nothing was chosen.";

/// What is said where the document changed while its pages were looked at.
pub const OTHERS_NOW: &str = "The pages are others now. Nothing was chosen.";

/// What a window waits for that was told to choose pages.
#[derive(Debug)]
pub enum Waited {
    /// Each page is looked at.
    Looked(Looking),
    /// The names of this document's pages, for the dialogue of *Page Range…*: in a worker they are read there.
    Names(DocumentId),
}

/// The choice of the document in front, which is given the number of pages there are.
pub fn choice(state: &mut WindowState) -> &mut PageChoice {
    // Not the answer to a question, which over a worker may be of before the pages moved.
    if let Some((front, count)) = state.viewer.page_of(state.documents.focused()) {
        state.showing.choice.of(count, front);
    }
    &mut state.showing.choice
}

/// What `document` calls its pages, for *Page Range…*.
///
/// # Errors
///
/// [`NotYet`] where the viewer has not said it. A range of pages without their names would choose others: *5*
/// is the page called so before it is the fifth.
pub fn by_name(viewer: &Seat, document: DocumentId) -> Result<PagesByName, NotYet> {
    let names = viewer.page_names(document)?;
    Ok(PagesByName::of(names.into_iter()))
}

/// One of the commands of *Choose Pages*: the list that is asked first, where there is one.
pub fn choose<W: NativeWindow + ?Sized>(window: &mut W, which: WhichOnes) -> Option<ListOf> {
    let state = window.state_mut();
    let choice = choice(state);
    if let Some(of) = choice.at_once(which) {
        choice.these(of);
        window.show_the_choice();
        return None;
    }
    let what = match which {
        WhichOnes::SameSize => LookFor::TheSizeOf(choice.at().unwrap_or(0)),
        WhichOnes::Empty => LookFor::Empty,
        _ => {
            let front = state.documents.focused();
            if let Ok(pages) = by_name(&state.viewer, front) {
                return Some(ListOf::PageRange(pages));
            }
            state.choosing = Some(Waited::Names(front));
            window.look_for_answers();
            return None;
        }
    };
    let document = state.documents.focused();
    let begun = state
        .viewer
        .pages_reader(document)
        .and_then(|reader| Looking::begin(reader, document, what).ok());
    let said = begun
        .as_ref()
        .map_or_else(|| NOT_LOOKED_AT.to_owned(), Looking::says);
    state.choosing = begun.map(Waited::Looked);
    window.say(&said);
    window.look_for_answers();
    None
}

/// The range was typed.
pub fn range_chosen<W: NativeWindow + ?Sized>(
    window: &mut W,
    of: &PagesByName,
    answer: &ListAnswer,
) {
    if let Ok(pages) = of.named(answer.typed.line(0)) {
        choice(window.state_mut()).these(pages);
        window.show_the_choice();
    }
}

/// When pages that are looked at are looked for again.
#[must_use]
pub fn interval(state: &WindowState) -> Option<Duration> {
    state.choosing.as_ref().map(|_| Looking::interval())
}

/// Chooses the pages that were looked for, once they are found.
pub(crate) fn look<W: NativeWindow + ?Sized>(window: &mut W) {
    let state = window.state_mut();
    let looking = match &state.choosing {
        None => return,
        Some(Waited::Looked(looking)) => looking,
        Some(Waited::Names(document)) => {
            let document = *document;
            let is_gone =
                state.documents.focused() != document || state.viewer.ended_of(document).is_some();
            let names = by_name(&state.viewer, document).ok();
            if is_gone || names.is_some() {
                state.choosing = None;
            }
            if let Some(names) = names.filter(|_| !is_gone) {
                window.offer_the_next(ListOf::PageRange(names));
            }
            return;
        }
    };
    let said = match looking.found() {
        Ok(None) => looking.says(),
        Err(()) => {
            state.choosing = None;
            NOT_LOOKED_AT.to_owned()
        }
        Ok(Some(found)) => {
            state.choosing = None;
            if found.document != state.documents.focused() || choice(state).pages() != found.count {
                OTHERS_NOW.to_owned()
            } else if let Some(none) = found.says() {
                none.to_owned()
            } else {
                let choice = choice(state);
                choice.these(found.pages);
                let many = crate::page_choice::pages_chosen(choice.len(), found.count);
                window.show_the_choice();
                many
            }
        }
    };
    window.say(&said);
}

/// The pages of `document` went where `went` says.
pub(crate) fn rearranged<W: NativeWindow + ?Sized>(
    window: &mut W,
    document: DocumentId,
    went: &[Option<usize>],
) {
    let state = window.state_mut();
    // What was looked at is where it was no more.
    state.choosing = None;
    if state.documents.focused() == document {
        let (front, count) = state.viewer.page_of(document).unwrap_or((0, went.len()));
        state.showing.choice.follow(went, count);
        state.page_pictures.rearranged(document, went);
        state.showing.choice.turned_to(front);
    } else {
        let count = state.viewer.page_of(document).map(|(_, count)| count);
        if let Some((showing, count)) = state.documents.parked_mut(document).zip(count) {
            showing.choice.follow(went, count);
        }
    }
}

/// The page in front of `document` is `page`.
pub(crate) fn turned<W: NativeWindow + ?Sized>(window: &mut W, document: DocumentId, page: usize) {
    let state = window.state_mut();
    if state.documents.focused() != document {
        if let Some(showing) = state.documents.parked_mut(document) {
            showing.choice.turned_to(page);
        }
        return;
    }
    let before = state.showing.choice.times();
    state.showing.choice.turned_to(page);
    if state.showing.choice.times() != before {
        window.show_the_choice();
    }
}

/// A page of the list was pressed.
pub fn press<W: NativeWindow + ?Sized>(window: &mut W, page: usize, held: Modifiers) {
    let came = choice(window.state_mut()).press(page, held);
    does(window, came);
}

/// The button came up, `dragged` where pages had moved with it.
pub fn release<W: NativeWindow + ?Sized>(window: &mut W, dragged: bool) {
    let came = choice(window.state_mut()).release(dragged);
    does(window, came);
}

/// The pages chosen are dragged, and would stand `at` if they were let go now. How many they are.
pub fn drag<W: NativeWindow + ?Sized>(window: &mut W, at: Option<super::DropAt>) -> usize {
    let choice = choice(window.state_mut());
    let before = choice.times();
    let many = choice.drag(at);
    if choice.times() != before {
        window.show_the_choice();
    }
    many
}

/// A rectangle is dragged round `inside`, or is finished with `None`.
pub fn round<W: NativeWindow + ?Sized>(window: &mut W, inside: Option<&[usize]>, held: Modifiers) {
    let choice = choice(window.state_mut());
    match inside {
        Some(inside) => choice.round(inside.iter().copied(), held),
        None => choice.round_ends(),
    }
    window.show_the_choice();
}

/// A key was pressed in the list, and what the window still does for it: the page is shown already.
pub fn key<W: NativeWindow + ?Sized>(
    window: &mut W,
    key: Key,
    held: Modifiers,
    rows: Rows,
) -> Came {
    let larger = match key {
        Key::Plus | Key::Equals => Some(true),
        Key::Minus => Some(false),
        _ => None,
    };
    if let Some(larger) = larger.filter(|_| !held.alt)
        && crate::page_grid::step(window, larger)
    {
        return Came::Here;
    }
    let came = choice(window.state_mut()).key(key, held, rows);
    does(window, came);
    came
}

fn does<W: NativeWindow + ?Sized>(window: &mut W, came: Came) {
    match came {
        Came::NotHere => return,
        Came::Show(page) | Came::Read(page) => {
            if window.a_row_may_act() {
                window.dispatch(viewer_core::Command::GoTo(viewer_core::PageTarget::Index(
                    page,
                )));
            }
        }
        Came::Do(work) => {
            if window.a_row_may_act() {
                let command = window.state().showing.choice.work(work);
                window.dispatch(command);
            }
        }
        Came::Here | Came::Leave => {}
    }
    // Enter and Escape in the grid end it, and the page has its place again.
    if matches!(came, Came::Read(_) | Came::Leave) {
        crate::page_grid::give(window, false);
    }
    window.show_the_choice();
}

//! The states a file was saved in, listed and opened (ADR 11332).
//!
//! ISO 32000-2 §7.5.6 has an update "appended to the end of the file, leaving its original contents
//! intact", so the file up to an earlier end is the file as it was then. [`Document::ends`] finds the
//! ends. What an update did is said in what a person sees of a document — its pages, its notes, its
//! fields, its signatures — and the rest is left at being something else.

use std::collections::BTreeSet;

use pdf_model::{Pages, metadata::Information, submission::is_markup};
use pdf_syntax::{Date, Dictionary, Document, Object, ObjectId, xref::Location};

use super::{Arriving, Route, Viewer};
use crate::open::Open;
use crate::{DocumentId, Event};

/// How many states are read for the list, the newest: a file updated more often than this is listed
/// from there on, and says so.
const MOST_LISTED: usize = 100;

/// One state a file was saved in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarlierState {
    /// Its place among them, from zero, the oldest first: what
    /// [`crate::Command::OpenEarlierState`] takes.
    pub state: usize,
    /// When it was made, where the document said so in it: its date of change where that is not the
    /// one of the state before, or for the first state the one it was begun on.
    pub at: Option<Date>,
    /// What the update made that led to it; `None` for the first, and for one that cannot be read.
    pub did: Option<Did>,
}

/// What one update did, as far as a person sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Did {
    /// How many pages there were before it, and how many after.
    pub pages: (usize, usize),
    /// How many pages show something else, not counting their notes and fields.
    pub pages_changed: usize,
    /// How many notes were put on the pages.
    pub notes_added: usize,
    /// How many were changed.
    pub notes_changed: usize,
    /// How many were taken away.
    pub notes_removed: usize,
    /// How many fields say something else.
    pub fields: usize,
    /// Whether a signature was added.
    pub signed: bool,
    /// Whether the title, the author, the subject or the keywords were changed.
    pub about: bool,
}

/// The states of a file, the newest first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Listed {
    /// Those that were read, the newest first. The first is the file as it is on the disk.
    pub states: Vec<EarlierState>,
    /// How many older ones there are that were not.
    pub older: usize,
}

/// The ends of the states of `open`, found once.
fn ends(open: &Open) -> &[usize] {
    open.ends.get_or_init(|| open.opened.ends())
}

/// The file of `open` as it stood at its end `state`.
fn at(open: &Open, state: usize) -> Result<Document, String> {
    let ends = ends(open);
    let end = *ends.get(state).ok_or_else(|| {
        format!(
            "this file has {} state(s), and that is not one of them",
            ends.len()
        )
    })?;
    let bytes = open
        .opened
        .bytes()
        .prefix(end)
        .map_err(|error| error.to_string())?;
    open.opened
        .open_revision(bytes)
        .map_err(|error| error.to_string())
}

impl Viewer {
    /// In how many states the file of `document` was saved, as far as they are still in it: one for a
    /// file nobody added anything to, and none for a file that does not say.
    ///
    /// Looked for once in a document, and not before somebody asks: page one needs none of it. A file
    /// of one cross-reference section, which opening it counted, is not looked through at all.
    #[must_use]
    pub fn states_of(&self, document: DocumentId) -> usize {
        self.documents.get(&document).map_or(0, |open| {
            match open.opened.xref().section_offsets().len() {
                one @ (0 | 1) => one,
                _ => ends(open).len(),
            }
        })
    }

    /// The states the file of `document` was saved in and what each save did.
    ///
    /// Reads the pages of every state it lists, so a window asks for it when a person does.
    #[must_use]
    pub fn earlier_states(&self, document: DocumentId) -> Listed {
        let Some(open) = self.documents.get(&document) else {
            return Listed::default();
        };
        let many = ends(open).len();
        let older = many.saturating_sub(MOST_LISTED);
        // One state more than is listed, for the oldest of them to be compared with.
        let mut before = older.checked_sub(1).and_then(|state| at(open, state).ok());
        let mut states = Vec::new();
        for state in older..many {
            let now = at(open, state).ok();
            let day = |file: &Document| Information::read(file).modified_date();
            // A save that wrote no day left the one of the save before it, which is not its own.
            let old = before.as_ref().and_then(day);
            states.push(EarlierState {
                state,
                at: now.as_ref().and_then(|now| {
                    let begun = || Information::read(now).created_date();
                    let said = day(now).filter(|day| old != Some(*day));
                    said.or_else(|| (state == 0).then(begun).flatten())
                }),
                did: before
                    .as_ref()
                    .zip(now.as_ref())
                    .map(|(before, now)| did(before, now)),
            });
            before = now;
        }
        states.reverse();
        Listed { states, older }
    }

    /// [`crate::Command::OpenEarlierState`]: state `state` of `of`, opened as document `id` and marked
    /// read-only as a signed revision is.
    pub(super) fn open_earlier_state(
        &mut self,
        id: DocumentId,
        of: DocumentId,
        state: usize,
        events: &mut Vec<Event>,
    ) {
        let failed = |reason: String| Event::OpenFailed {
            document: id,
            reason,
        };
        let Some(open) = self.documents.get(&of) else {
            events.push(failed(
                "the document whose earlier state it is is not open".to_owned(),
            ));
            return;
        };
        let many = ends(open).len();
        let document = match at(open, state) {
            Ok(document) => document,
            Err(why) => {
                events.push(failed(format!("that state cannot be shown: {why}")));
                return;
            }
        };
        let named = format!("as it was in state {} of {many}", state.saturating_add(1));
        let note = format!("this is the document {named}. It can be read and not changed");
        self.locked = None;
        self.arriving.remove(&id);
        let mut view = Open::around(document);
        view.signed_view = Some(named);
        self.take_in(
            id,
            Arriving::of(view, None, Route::Host, Some(note)),
            events,
        );
    }
}

/// What the update did that made `now` out of `before`.
fn did(before: &Document, now: &Document) -> Did {
    let changed = changed(before, now);
    let (old, new) = (Shown::of(before), Shown::of(now));
    let about = |document: &Document| {
        let about = Information::read(document);
        (about.title, about.author, about.subject, about.keywords)
    };
    let fields = changed
        .iter()
        .filter(|id| {
            // What a signature's field holds is the signature, which is said by itself.
            value(now, **id) != value(before, **id)
                && now
                    .get(**id)
                    .as_dict()
                    .is_some_and(|dict| now.get_key(dict, "V").as_dict().is_none())
        })
        .count();
    Did {
        pages: (old.pages.len(), new.pages.len()),
        pages_changed: new
            .pages
            .iter()
            .filter(|(page, painted)| {
                old.pages.iter().any(|(id, _)| id == page)
                    && (painted.iter().any(|id| changed.contains(id))
                        || old
                            .pages
                            .iter()
                            .any(|(id, earlier)| id == page && earlier != painted))
            })
            .count(),
        notes_added: new.notes.difference(&old.notes).count(),
        notes_changed: new
            .notes
            .intersection(&old.notes)
            .filter(|id| changed.contains(id))
            .count(),
        notes_removed: old.notes.difference(&new.notes).count(),
        fields,
        signed: changed.iter().any(|id| {
            now.get(*id)
                .as_dict()
                .is_some_and(|dict| dict.get("ByteRange").is_some())
        }),
        about: about(before) != about(now),
    }
}

/// The value of the field `id` in `document`, as it is written there.
fn value(document: &Document, id: ObjectId) -> Option<Object> {
    document.get(id).as_dict()?.get("V").cloned()
}

/// What a page shows, by the objects it is made of.
#[derive(Default)]
struct Shown {
    /// Each page, with the streams that paint it.
    pages: Vec<(ObjectId, Vec<ObjectId>)>,
    /// The notes on them.
    notes: BTreeSet<ObjectId>,
}

impl Shown {
    fn of(document: &Document) -> Self {
        let mut shown = Self::default();
        for page in Pages::new(document).every().iter().flatten() {
            let Some(id) = page.id else { continue };
            shown
                .pages
                .push((id, references(document, &page.dict, "Contents")));
            shown.notes.extend(
                references(document, &page.dict, "Annots")
                    .into_iter()
                    .filter(|id| {
                        document
                            .get(*id)
                            .as_dict()
                            .is_some_and(|annotation| is_markup(document, annotation))
                    }),
            );
        }
        shown
    }
}

/// The objects that `key` of `page` names, itself or in an array.
fn references(document: &Document, page: &Dictionary, key: &str) -> Vec<ObjectId> {
    match (page.get(key), document.get_key(page, key)) {
        (_, Object::Array(items)) => items.iter().filter_map(Object::as_reference).collect(),
        (Some(Object::Reference(id)), _) => vec![*id],
        _ => Vec::new(),
    }
}

/// The objects the update wrote and that say something else than before: many programs write again
/// what they did not change.
fn changed(before: &Document, now: &Document) -> BTreeSet<ObjectId> {
    let place = |document: &Document, number: u32| {
        let location = document.xref().location(number)?;
        // An object in a stream stands where the stream does.
        let stream = match location {
            Location::InStream { stream, .. } => document.xref().location(stream),
            Location::Offset(_) | Location::Supplied => None,
        };
        Some((location, stream))
    };
    now.xref()
        .object_numbers()
        .filter(|number| place(before, *number) != place(now, *number))
        .map(|number| ObjectId::new(number, 0))
        .filter(|id| before.get(*id) != now.get(*id))
        .collect()
}

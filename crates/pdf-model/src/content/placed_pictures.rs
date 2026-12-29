//! How large a page places each picture it names, for a writer that asks how many dots an inch a
//! picture has (ADR 11056).
//!
//! ISO 32000-2 §8.9.5.1 leaves a picture's size to the page: an image is drawn into the unit square
//! of user space, so the current transformation matrix at the `Do` (§8.3.3) is all that says how
//! large it stands. That matrix is a product of everything around the `Do`: the page's `cm`s, the
//! `/Matrix` of each form, a pattern's, a glyph's font matrix, an annotation's box. The interpreter
//! multiplies them for every page it draws, so it is asked, and no second walk of the content can
//! disagree with it.
//!
//! **Nothing is drawn of a picture here**, which is where the time and the memory of a page of
//! photographs go: the place is noted at the `Do` and the samples are never decoded. A picture that
//! optional content hides (§8.11) is placed as well, since a person may show it; the forms that are
//! hidden are entered for the same reason.
//!
//! It is filled at two sites that already hold the fact, the `Do` and the start of a nested stream,
//! as [`mod@super::survey`] is; it is not an observer of the graphics state (`doc/questions/A61`).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use pdf_render::Transform;
use pdf_syntax::{Document, ObjectId};

use super::{FontCache, Keep, Ledger, Supply, Unsupported, interpreted, unwatched};
use crate::page::Page;

/// The pictures one page places, and the content streams that were read to know it.
#[derive(Debug, Clone, Default)]
pub struct PlacedPictures {
    /// Each picture, with the widest and the highest it stands, in points.
    largest: BTreeMap<ObjectId, [f32; 2]>,
    /// The nested streams that ran, and the page.
    read: BTreeSet<ObjectId>,
    /// Whether something ended the reading before the end.
    cut_short: bool,
}

impl PlacedPictures {
    /// Each picture the page names in a `Do`, with the widest and the highest it stands, in
    /// seventy-seconds of an inch: `/UserUnit` (§7.7.3.3) is in it.
    pub fn largest(&self) -> impl Iterator<Item = (ObjectId, [f32; 2])> + '_ {
        self.largest.iter().map(|(id, size)| (*id, *size))
    }

    /// The page and the forms, patterns, glyphs, appearances and mask groups that were read. A
    /// picture that some other stream names may stand there at a size nobody knows.
    #[must_use]
    pub const fn read(&self) -> &BTreeSet<ObjectId> {
        &self.read
    }

    /// Whether a limit or damage ended the reading of some stream before its end, so that a picture
    /// may stand larger than is said here.
    #[must_use]
    pub const fn cut_short(&self) -> bool {
        self.cut_short
    }

    /// A `Do` places `picture` under `transform`.
    pub(super) fn placed(&mut self, picture: Option<ObjectId>, transform: Transform) {
        let Some(picture) = picture else {
            return;
        };
        let wide = transform.a.hypot(transform.b);
        let high = transform.c.hypot(transform.d);
        let [widest, highest] = self.largest.entry(picture).or_insert([0.0; 2]);
        *widest = widest.max(wide);
        *highest = highest.max(high);
    }

    /// A content stream has begun to run.
    pub(super) fn begun(&mut self, stream: Option<ObjectId>) {
        self.read.extend(stream);
    }
}

/// Reads a page for the size each of its pictures stands at, and draws no picture.
///
/// `fonts` is the document's cache, as [`super::interpret_with_fonts`] takes it.
#[must_use]
pub fn place_pictures(document: &Document, page: &Page, fonts: &FontCache) -> PlacedPictures {
    let mut view = unwatched(document);
    view.enter_hidden_forms(true);
    let ledger = RefCell::new(Ledger::placing());
    let (interpretation, _) = interpreted(
        document,
        page,
        &view,
        fonts,
        &Supply::NONE,
        Keep::Nothing,
        Some(&ledger),
    );
    // not a repair: the ledger was made by `Ledger::placing`, so it holds the places; no value the
    // file states is read here.
    let mut placed = ledger.into_inner().into_pictures().unwrap_or_default();
    placed.cut_short = interpretation.unsupported.iter().any(|said| {
        matches!(
            said,
            Unsupported::LimitReached { .. }
                | Unsupported::FormEntryAllowance(_)
                | Unsupported::NestingCycle { .. }
                | Unsupported::ListBytes { .. }
                | Unsupported::ResidentBytes { .. }
                | Unsupported::Content { .. }
                | Unsupported::PageDictionary { .. }
                | Unsupported::DamagedContentStream { .. }
        )
    });
    placed
}

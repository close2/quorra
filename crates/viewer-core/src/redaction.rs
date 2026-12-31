//! Marking what is to be taken out of a document: ISO 32000-2 §12.5.6.23's first step (ADR 11410).
//!
//! A mark is an annotation in the log beside the document, as a highlight is, and takes nothing out of
//! the page. What is here is what a host says of the places ([`Marking`]), what it is told of the marks
//! there are ([`Marks`]), and the reader it finds a word on every page with ([`WordsReader`]).

mod places;

use std::sync::Arc;

use pdf_model::progress::Speculation;
use pdf_syntax::ObjectId;

use crate::open::Open;

pub(crate) use places::over_the_words;

/// The most places one [`crate::Edit::Redact`] marks. Each is an annotation, drawn on its page and made
/// again at every undo; a word that stands in more places than this is no word to take out by itself.
pub const MOST_PLACES_AT_ONCE: usize = 5000;

/// Where a page is marked.
#[derive(Debug, Clone, PartialEq)]
pub enum Marking {
    /// Over the selected words, line by line.
    Selected,
    /// Over the rectangle between two points, in device pixels from the viewport's top-left corner.
    Area {
        /// One corner.
        from: (f32, f32),
        /// The opposite one.
        to: (f32, f32),
    },
    /// Over places found before, each a mark of its own and all of them one step to undo.
    Places {
        /// The words that were looked for, which the list of what was done names.
        words: String,
        /// Where they stand.
        places: Arc<[Place]>,
    },
}

/// One place on one page: a word found, which a line's end may have cut in two.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Which page, zero-based.
    pub page: usize,
    /// The quadrilaterals round it, in the page's default user space.
    pub quads: Vec<[f32; 8]>,
}

/// The marks of a document as they stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Marks {
    /// How many this session set.
    pub mine: usize,
    /// Whether the file brought some of its own, on the pages shown so far. No page is read for it.
    pub in_file: bool,
}

impl Marks {
    /// Whether there is one at all.
    #[must_use]
    pub const fn any(self) -> bool {
        self.mine > 0 || self.in_file
    }
}

/// A page with marks on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkedPage {
    /// Which page, zero-based.
    pub page: usize,
    /// How many of its marks this session set.
    pub mine: usize,
    /// How many the file brought.
    pub in_file: usize,
}

/// Finds a word on a document's pages, one page at a time, on a thread of the host's
/// ([`crate::Viewer::words`]). The core spawns nothing.
#[derive(Debug)]
pub struct WordsReader {
    document: Arc<pdf_syntax::Document>,
    view: pdf_model::view::ViewState,
    fonts: Arc<pdf_model::FontCache>,
    count: usize,
    tagged: bool,
    stop: Speculation,
}

impl WordsReader {
    pub(crate) fn of(open: &Open) -> Self {
        Self {
            document: Arc::clone(&open.document),
            view: open.view.clone(),
            fonts: Arc::clone(&open.fonts),
            count: open.page_count,
            tagged: pdf_model::structure::MarkInfo::read(&open.document).marked,
            stop: Speculation::new(),
        }
    }

    /// How many pages there are to read.
    #[must_use]
    pub const fn page_count(&self) -> usize {
        self.count
    }

    /// What stops a reading that nobody waits for any more.
    #[must_use]
    pub fn stop(&self) -> Speculation {
        self.stop.clone()
    }

    /// Where `needle` stands on page `page`, found as [`crate::Query::Find`] finds it, or nothing where
    /// there is no such page or the reading was stopped. A word drawn twice on one spot is one place:
    /// the mark over either is the same.
    ///
    /// A page without an object of its own has no places: no save could write a mark on it.
    #[must_use]
    pub fn read(&self, page: usize, needle: &str) -> Option<Vec<Place>> {
        if self.stop.is_cancelled() {
            return None;
        }
        let object = self.view.pages_of(&self.document).get(page)?;
        if object.id.is_none() {
            return Some(Vec::new());
        }
        let content = self.stop.during(|| {
            pdf_model::content::interpret_with_fonts(
                &self.document,
                &object,
                &self.view,
                &self.fonts,
            )
        });
        if self.stop.is_cancelled() {
            return None;
        }
        let order = crate::select::Order::of(&content.text, &content.text_layer, self.tagged);
        let mut places: Vec<Place> = Vec::new();
        for place in crate::select::find(&content.text, needle, &order)
            .into_iter()
            .filter_map(|range| over_the_words(&object, &content.text, &content.text_layer, range))
            .filter(|quads| !quads.is_empty())
            .map(|quads| Place { page, quads })
        {
            // One page has few enough of them to look through.
            if !places.contains(&place) {
                places.push(place);
            }
        }
        Some(places)
    }
}

/// Shapes of the display list's space in the default user space of `page`, which is where a mark's
/// quadrilaterals are written. A page's transform is a similarity with a flip and can always be turned
/// round; the `Option` is the type's.
pub(crate) fn in_user_space(
    page: &pdf_model::Page,
    shapes: Vec<[f32; 8]>,
) -> Option<Vec<[f32; 8]>> {
    let back = pdf_model::content::page_transform(page).invert()?;
    let mapped = shapes.into_iter().map(|quad| {
        let mut mapped = [0.0; 8];
        for (corner, out) in quad
            .as_chunks::<2>()
            .0
            .iter()
            .zip(mapped.as_chunks_mut::<2>().0)
        {
            let point = back.apply(pdf_render::Point {
                x: corner[0],
                y: corner[1],
            });
            *out = [point.x, point.y];
        }
        mapped
    });
    let mut runs: Vec<[f32; 8]> = Vec::new();
    for quad in mapped {
        match runs.last_mut() {
            Some(last) if goes_on(last, &quad) => {
                last[2..6].copy_from_slice(&quad[2..6]);
            }
            _ => runs.push(quad),
        }
    }
    Some(runs)
}

/// Whether `next` stands on the line of `last`, as high, and begins where it ends: letters of one run,
/// whichever way the page lies. [`crate::select::quads_for`] joins those of a line that runs across the
/// screen and leaves a turned page's one by one, and a mark on such a page would be a frame for each
/// letter.
fn goes_on(last: &[f32; 8], next: &[f32; 8]) -> bool {
    /// How far apart two corners may be that are one, in hundredths of the line's height: what the
    /// way there and back through the page's transform rounds off.
    const NEAR: f32 = 0.01;
    let corner = |quad: &[f32; 8], at: usize| {
        let [x, y] = quad.as_chunks::<2>().0[at];
        (x, y)
    };
    let height = {
        let ((x0, y0), (x3, y3)) = (corner(last, 0), corner(last, 3));
        (x3 - x0).hypot(y3 - y0)
    };
    let meet =
        |(ax, ay): (f32, f32), (bx, by): (f32, f32)| (ax - bx).hypot(ay - by) <= NEAR * height;
    meet(corner(last, 1), corner(next, 0)) && meet(corner(last, 2), corner(next, 3))
}

/// The rectangle between two corners as a quadrilateral, or nothing where it has no width or height.
pub(crate) fn rectangle(from: (f32, f32), to: (f32, f32)) -> Option<[f32; 8]> {
    let (left, right) = (from.0.min(to.0), from.0.max(to.0));
    let (bottom, top) = (from.1.min(to.1), from.1.max(to.1));
    (right > left && top > bottom).then_some([left, bottom, right, bottom, right, top, left, top])
}

impl Open {
    /// Has the mark the keyboard is on show what will stand there, and no other.
    pub(crate) fn aim(&mut self) {
        self.aim_at(self.focus);
    }

    /// [`Self::aim`] for an annotation a list goes to, which has not the focus.
    pub(crate) fn aim_at(&mut self, annotation: Option<ObjectId>) {
        let mark =
            annotation.filter(|id| self.view.redaction_answers_the_pointer(&self.document, *id));
        if self.view.aim_at(mark) {
            self.stale();
        }
    }

    /// [`crate::Viewer::marked_pages`].
    pub(crate) fn marked_pages(&self) -> Vec<MarkedPage> {
        let mut mine: std::collections::HashMap<ObjectId, usize> = std::collections::HashMap::new();
        for (_, page) in self.view.redactions() {
            let count = mine.entry(page).or_default();
            *count = count.saturating_add(1);
        }
        let pages = self.view.pages_of(&self.document);
        (0..self.page_count)
            .filter_map(|index| {
                let page = pages.get(index)?;
                let in_file = pdf_model::view::Listed::on(&self.document, &page)
                    .annotations()
                    .iter()
                    .filter(|id| {
                        self.view.is_redaction(&self.document, **id) && !self.view.is_removed(**id)
                    })
                    .count();
                let mine = page.id.and_then(|id| mine.get(&id)).copied().unwrap_or(0);
                (mine > 0 || in_file > 0).then_some(MarkedPage {
                    page: index,
                    mine,
                    in_file,
                })
            })
            .collect()
    }

    /// The marks this session set, and whether the file brought any on the pages shown so far.
    pub(crate) fn marks(&mut self) -> Marks {
        let shown: Vec<(ObjectId, Vec<ObjectId>)> = self
            .on_screen
            .iter()
            .filter_map(|shown| {
                let page = shown.object.id?;
                (!self.marks_in_file.contains_key(&page)).then(|| {
                    let marks = pdf_model::view::Listed::on(&self.document, &shown.object)
                        .annotations()
                        .iter()
                        .copied()
                        .filter(|id| self.view.is_redaction(&self.document, *id))
                        .collect();
                    (page, marks)
                })
            })
            .collect();
        self.marks_in_file.extend(shown);
        Marks {
            mine: self.view.redactions().count(),
            in_file: self
                .marks_in_file
                .values()
                .flatten()
                .any(|id| !self.view.is_removed(*id)),
        }
    }
}

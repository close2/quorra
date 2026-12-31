//! The place of one thing done, read for a small picture of it beside its line in *What I Changed*
//! (ADR 11535).
//!
//! The picture shows the page as it was right after the thing was done, whatever was done since. Finding
//! that state costs one replay of the log on the thread that has the document; reading the page is the
//! dear part and a host does it with a [`StepPlaceReader`] on a thread of its own. The core spawns
//! nothing, and nothing here goes through the queue of the pages on the screen.

use std::sync::Arc;

use pdf_model::progress::Speculation;
use pdf_render::{DisplayList, Point, Rect};

use crate::open::Open;
use crate::past::Moment;

/// What there is to be seen of a thing done: [`crate::Viewer::step_place`]'s answer.
#[derive(Debug)]
pub enum StepPlace {
    /// It is on no page: a title, a file put into the document, a save.
    Nowhere,
    /// Its page is not in the document any more.
    Gone,
    /// It is on this page.
    At(Box<StepPlaceReader>),
}

/// Reads the page a thing was done on, as it was right after.
#[derive(Debug)]
pub struct StepPlaceReader {
    document: Arc<pdf_syntax::Document>,
    view: pdf_model::view::ViewState,
    fonts: Arc<pdf_model::FontCache>,
    page: pdf_model::Page,
    /// What it takes of the page in default user space, where that is known.
    place: Option<[f32; 4]>,
    stop: Speculation,
}

/// A page read for the picture of a place on it.
#[derive(Debug)]
pub struct ReadPlace {
    /// What the page paints.
    pub list: DisplayList,
    /// What was done takes this of it, in the space of [`Self::list`]: a rectangle without a size where it
    /// is a point, and nothing where only the page is known.
    pub at: Option<Rect>,
}

impl StepPlace {
    /// Where the line named `at` was done in `open`.
    pub(crate) fn of(open: &mut Open, at: Moment) -> Self {
        let place = open.place_of(at);
        let document = Arc::clone(&open.document);
        let then = open.as_it_was_after(place, |then| {
            let (index, place) = then.where_was(at)?;
            let page = then.page(index)?;
            let mut view = then.view.clone();
            // What a search of the comments leaves pale is no part of what was done.
            view.draw_pale(std::collections::BTreeSet::new());
            // A window's own controls do not stand over a small picture, so the fields say what is in them.
            view.set_widget_appearances(pdf_model::view::WidgetAppearances::Drawn);
            let fonts = if Arc::ptr_eq(&then.document, &document) {
                Arc::clone(&then.fonts)
            } else {
                // The cache is the present document's, and another one is asked here.
                Arc::default()
            };
            Some((
                index,
                Box::new(StepPlaceReader {
                    document: Arc::clone(&then.document),
                    view,
                    fonts,
                    page,
                    place,
                    stop: Speculation::new(),
                }),
            ))
        });
        let Some((index, reader)) = then else {
            return Self::Nowhere;
        };
        // Pages come behind the others and go from there, so a page still here is at its number.
        let still = open
            .page(index)
            .is_some_and(|page| page.id == reader.page.id);
        if still { Self::At(reader) } else { Self::Gone }
    }
}

impl StepPlaceReader {
    /// The first page of `open`, as its file has it: nothing a person typed or put there is on it. Nothing
    /// for a document that is encrypted, which leaves no picture of itself anywhere.
    pub(crate) fn of_the_first_page(open: &Open) -> Option<Self> {
        let document = Arc::clone(&open.document);
        if document.is_encrypted() {
            return None;
        }
        Some(Self {
            view: pdf_model::view::ViewState::of(&document),
            fonts: Arc::clone(&open.fonts),
            page: open.page(0)?,
            place: None,
            stop: Speculation::new(),
            document,
        })
    }

    /// What stops a reading that nobody waits for any more.
    #[must_use]
    pub fn stop(&self) -> Speculation {
        self.stop.clone()
    }

    /// The page read, or nothing where the reading was stopped.
    #[must_use]
    pub fn read(&self) -> Option<ReadPlace> {
        let content = self.stop.during(|| {
            pdf_model::content::interpret_with_fonts(
                &self.document,
                &self.page,
                &self.view,
                &self.fonts,
            )
        });
        if self.stop.is_cancelled() {
            return None;
        }
        let to_list = pdf_model::content::page_transform(&self.page);
        Some(ReadPlace {
            list: content.display_list,
            at: self.place.map(|[left, bottom, right, top]| {
                Rect::from_corners(
                    to_list.apply(Point::new(left, bottom)),
                    to_list.apply(Point::new(right, top)),
                )
            }),
        })
    }
}

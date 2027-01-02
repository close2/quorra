//! A document's pages read for small pictures of them, and for what each of them is, beside the thread that
//! draws (ADR 11705).
//!
//! The list of pages and its grid show a picture of every page a person sees, and *Choose Pages* asks of every
//! page whether anything is on it and how large it is. Each costs what reading a page costs, so a host asks
//! on a thread of its own with this, as it asks for the words with a [`crate::WordsReader`].

use std::sync::Arc;

use pdf_model::progress::Speculation;

use crate::elsewhere::{ReadsElsewhere, unless_stopped};
use crate::{DocumentId, PictureOf, ReadPlace};

/// Reads the pages of a document as they stand: [`crate::Viewer::pages_reader`]'s answer.
#[derive(Debug)]
pub struct PagesReader {
    from: From,
    count: usize,
    stop: Speculation,
}

/// Where a [`PagesReader`] reads.
#[derive(Debug, Clone)]
enum From {
    /// In this process.
    Here(Arc<Here>),
    /// Where the document is.
    Elsewhere(Arc<dyn ReadsElsewhere>, DocumentId),
}

/// What a reading in this process holds.
#[derive(Debug)]
struct Here {
    document: Arc<pdf_syntax::Document>,
    view: pdf_model::view::ViewState,
    fonts: Arc<pdf_model::FontCache>,
    references: Arc<pdf_model::reference::Supply>,
}

impl PagesReader {
    pub(crate) fn of(open: &crate::open::Open) -> Self {
        let mut view = open.view.clone();
        // What a search of the comments leaves pale is no part of a page.
        view.draw_pale(std::collections::BTreeSet::new());
        // A window's own controls do not stand over a small picture, so the fields say what is in them.
        view.set_widget_appearances(pdf_model::view::WidgetAppearances::Drawn);
        Self {
            from: From::Here(Arc::new(Here {
                document: Arc::clone(&open.document),
                view,
                fonts: Arc::clone(&open.fonts),
                references: Arc::clone(&open.references),
            })),
            count: open.page_count,
            stop: Speculation::new(),
        }
    }

    /// The reader of `document`, of `count` pages, that another process has open: it asks `there`.
    #[must_use]
    pub fn elsewhere(there: Arc<dyn ReadsElsewhere>, document: DocumentId, count: usize) -> Self {
        Self {
            from: From::Elsewhere(there, document),
            count,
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

    /// This reader once more, stopped by nobody.
    #[must_use]
    pub fn again(&self) -> Self {
        Self {
            from: self.from.clone(),
            count: self.count,
            stop: Speculation::new(),
        }
    }

    /// Page `page` read, or nothing where there is no such page or the reading was stopped.
    #[must_use]
    pub fn read(&self, page: usize) -> Option<ReadPlace> {
        unless_stopped(&self.stop, |stop| match &self.from {
            From::Here(here) => here.read(page, stop),
            From::Elsewhere(there, document) => {
                there.picture(PictureOf::Page(*document, page), stop)
            }
        })
    }

    /// How wide and how high page `page` is as a person sees it, turned as the document turns it, in the
    /// units of its own space (ISO 32000-2 §7.7.3.3's `/CropBox`, `/Rotate` and `/UserUnit`).
    #[must_use]
    pub fn size(&self, page: usize) -> Option<pdf_render::Size> {
        unless_stopped(&self.stop, |stop| match &self.from {
            From::Here(here) => here
                .view
                .pages_of(&here.document)
                .get(page)
                .map(|page| pdf_model::content::displayed_size(&page)),
            // A worker is asked for the page itself, which is the one question about a page it
            // answers beside what the window shows.
            From::Elsewhere(there, document) => there
                .picture(PictureOf::Page(*document, page), stop)
                .map(|read| read.list.page_size),
        })
    }
}

impl Here {
    fn read(&self, page: usize, stop: &Speculation) -> Option<ReadPlace> {
        let object = self.view.pages_of(&self.document).get(page)?;
        let content = stop.during(|| {
            pdf_model::content::interpret_importing(
                &self.document,
                &object,
                &self.view,
                &self.fonts,
                &self.references,
            )
        });
        Some(ReadPlace {
            list: content.display_list,
            at: None,
        })
    }
}

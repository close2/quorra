//! What is said about a document, read page by page beside the thread that draws (ADR 11378).
//!
//! A list of all comments asks more of a document than a window may wait for: every page's annotations,
//! and for the words under a highlight a reading of the page itself. So the viewer hands out a
//! [`CommentsReader`], which holds its own handles on the document and a copy of the view as it stands,
//! and a host reads with it on a thread of its own, in the order it likes and for as long as it likes.
//! The core spawns nothing.

use std::sync::Arc;

use pdf_model::popup::Comment;
use pdf_model::progress::Speculation;
use pdf_model::view::{Drawn, Listed};
use pdf_syntax::ObjectId;

use crate::elsewhere::{ReadsElsewhere, unless_stopped};
use crate::past::Thing;

/// Reads the comments of a document's pages: [`crate::Viewer::comments`]'s answer.
#[derive(Debug)]
pub struct CommentsReader {
    from: From,
    count: usize,
    stop: Speculation,
}

/// Where a [`CommentsReader`] reads.
#[derive(Debug, Clone)]
enum From {
    /// In this process.
    Here(Arc<Here>),
    /// Where the document is, to which so much was done ([`crate::Viewer::past_count`]).
    Elsewhere(Arc<dyn ReadsElsewhere>, u64),
}

/// What a reading in this process holds.
#[derive(Debug, Clone)]
struct Here {
    document: Arc<pdf_syntax::Document>,
    /// The view as it stood, less what a window draws pale: that is said by the list itself.
    view: pdf_model::view::ViewState,
    fonts: Arc<pdf_model::FontCache>,
    drawn: Drawn,
}

/// The comments of one page.
#[derive(Debug, Clone)]
pub struct CommentsOfPage {
    /// Which page, zero-based.
    pub page: usize,
    /// The comments, from the top of the page down.
    pub comments: Vec<CommentOnPage>,
    /// How many more there are than a page's list holds ([`pdf_model::popup::MOST_ON_A_PAGE`]).
    pub more: usize,
    /// What the page listed as it was read, by which [`CommentsReader::has_moved`] knows it again.
    listed: Listed,
}

/// One comment, with what was answered.
#[derive(Debug, Clone, PartialEq)]
pub struct CommentOnPage {
    /// The annotation.
    pub annotation: ObjectId,
    /// What it is to a person.
    pub kind: Thing,
    /// Whether it is a place to be blacked out (§12.5.6.23) that came with the file, and not one this
    /// session marked.
    pub marked_in_file: bool,
    /// The note whose words are its own to change ([`crate::Edit::SetNoteText`]), where it is one.
    pub note: Option<ObjectId>,
    /// Who: Table 172's `/T`.
    pub title: Option<String>,
    /// What it says.
    pub text: Option<String>,
    /// When: Table 166's `/M`, as the file spells it.
    pub modified: Option<String>,
    /// Its colour, red, green and blue from 0 to 1.
    pub colour: Option<[f32; 3]>,
    /// The words of the page it is over, where it marks words.
    pub marked: Option<String>,
    /// What was answered and the states it was given, as [`crate::PopupWindow::replies`] has them.
    pub replies: Vec<Comment>,
}

impl CommentsOfPage {
    /// The comments of `page` as another process read them.
    #[must_use]
    pub fn from_elsewhere(page: usize, comments: Vec<CommentOnPage>, more: usize) -> Self {
        Self {
            page,
            comments,
            more,
            listed: Listed::default(),
        }
    }

    /// This page without its comments: what [`CommentsReader::has_moved`] asks of it, for whoever gave
    /// the comments away.
    #[must_use]
    pub fn emptied(&self) -> Self {
        Self {
            page: self.page,
            comments: Vec::new(),
            more: self.more,
            listed: self.listed.clone(),
        }
    }
}

impl CommentsReader {
    pub(crate) fn of(open: &crate::open::Open) -> Self {
        let mut view = open.view.clone();
        view.draw_pale(std::collections::BTreeSet::new());
        Self {
            from: From::Here(Arc::new(Here {
                document: Arc::clone(&open.document),
                drawn: view.drawn(),
                view,
                fonts: Arc::clone(&open.fonts),
            })),
            count: open.page_count,
            stop: Speculation::new(),
        }
    }

    /// The reader of a document of `count` pages that another process has open: it asks `there`, which
    /// has the document as `past_count` names it.
    #[must_use]
    pub fn elsewhere(there: Arc<dyn ReadsElsewhere>, count: usize, past_count: u64) -> Self {
        Self {
            from: From::Elsewhere(there, past_count),
            count,
            stop: Speculation::new(),
        }
    }

    /// How many pages there are to read.
    #[must_use]
    pub const fn page_count(&self) -> usize {
        self.count
    }

    /// What stops a reading that nobody waits for any more: its thread then ends at the page it is at.
    #[must_use]
    pub fn stop(&self) -> Speculation {
        self.stop.clone()
    }

    /// This reader once more, stopped by nobody: what goes on where a stopped reading left off.
    #[must_use]
    pub fn again(&self) -> Self {
        Self {
            from: self.from.clone(),
            count: self.count,
            stop: Speculation::new(),
        }
    }

    /// The comments of page `page`, or nothing where there is no such page or the reading was stopped.
    ///
    /// A page that marks no words costs its annotations; one that does is read as a search reads it.
    #[must_use]
    pub fn read(&self, page: usize) -> Option<CommentsOfPage> {
        match &self.from {
            From::Here(here) => here.read(page, &self.stop),
            From::Elsewhere(there, _) => {
                unless_stopped(&self.stop, |stop| there.comments(page, stop))
            }
        }
    }

    /// Whether `page`, read with an `earlier` reader of the same document, may say something else now:
    /// what an edit changed is read again, and no other page.
    #[must_use]
    pub fn has_moved(&self, earlier: &Self, page: &CommentsOfPage) -> bool {
        if self.count != earlier.count {
            return true;
        }
        match (&self.from, &earlier.from) {
            (From::Here(now), From::Here(earlier)) => earlier
                .drawn
                .moved_to(&now.drawn)
                .reaches_annotations(&page.listed),
            (From::Elsewhere(_, now), From::Elsewhere(_, earlier)) => now != earlier,
            _ => true,
        }
    }
}

impl Here {
    /// [`CommentsReader::read`], until `stop`.
    fn read(&self, page: usize, stop: &Speculation) -> Option<CommentsOfPage> {
        if stop.is_cancelled() {
            return None;
        }
        let object = self.view.pages_of(&self.document).get(page)?;
        let (listed, more) = pdf_model::popup::listed(&self.document, &object, &self.view);
        let marks = listed
            .iter()
            .any(|comment| comment.marks_words(&self.document, &self.view));
        let content = marks.then(|| {
            stop.during(|| {
                pdf_model::content::interpret_with_fonts(
                    &self.document,
                    &object,
                    &self.view,
                    &self.fonts,
                )
            })
        });
        // What a stopped reading left is a part of the page, and its words are not the marked ones.
        if stop.is_cancelled() {
            return None;
        }
        let mine: std::collections::BTreeSet<ObjectId> =
            self.view.redactions().map(|(mark, _)| mark).collect();
        let comments = listed
            .into_iter()
            .map(|comment| CommentOnPage {
                marked: content.as_ref().and_then(|content| {
                    comment.marked(&self.document, &self.view, &object, content)
                }),
                annotation: comment.annotation,
                marked_in_file: comment.subtype == b"Redact" && !mine.contains(&comment.annotation),
                kind: crate::open::thing_of(&comment.subtype),
                note: comment.note,
                title: comment.title,
                text: comment.text,
                modified: comment.modified,
                colour: comment.colour.map(|colour| [colour.r, colour.g, colour.b]),
                replies: comment.replies,
            })
            .collect();
        Some(CommentsOfPage {
            page,
            comments,
            more,
            listed: Listed::on(&self.document, &object),
        })
    }
}

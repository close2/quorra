//! The answers a window holds of a viewer that is behind a pipe, and which it will want next.
//!
//! **An answer is lent as long as it is the last one, and is an answer only while it is current.** What a
//! window draws, it draws of the state it was last told, which is the state of the picture that stands
//! ([`Held::last`]); what it decides, it decides of the state after everything it sent
//! ([`Held::current`]). Between the two there is [`crate::NotYet`] (ADR 11569).

use std::borrow::Cow;

use viewer_confined::Reply;
use viewer_confined::wire::Question;
use viewer_core::{
    Answer, Holding, PageReadback, PageReports, PageStructure, PageText, Query, Selected,
};

use super::courier::{Answered, a_page_came};

/// How many answers are held whose question names a place, a page or a word, beside one of each that
/// does not: more than the rows a panel shows at once.
const MOST_PARTICULAR: usize = 256;

/// How many of those are pictures ([`Query::Thumbnail`], [`Query::AttachmentPreview`]), whose size the
/// document chose.
const MOST_PICTURES: usize = 32;

/// How many times the viewer is heard before a question the window no longer asks is no longer asked
/// ahead for it. Two and not one: a command may be sent before the window drew what it heard.
const ASKED_AHEAD_FOR: u64 = 2;

/// What is known of a question beside its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Kind {
    /// Its answer comes out of what a page's reading made, so it is not known while a page is read.
    of_the_page: bool,
    /// It is asked ahead where the window asked it lately: a window asks it after each command, and its
    /// answer is small. The others are a panel's, a picture's or a whole page's words, and are asked
    /// when they are asked for.
    ahead: bool,
    /// It names something, so that there may be many like it.
    particular: bool,
}

/// `query`'s kind. A question added to the vocabulary is placed here before this compiles.
const fn kind(query: Query<'_>) -> Kind {
    let (of_the_page, ahead, particular) = match query {
        Query::Frame
        | Query::Selection
        | Query::Highlight
        | Query::Focus
        | Query::Fields
        | Query::Popups
        | Query::Reports
        | Query::Readback => (true, true, false),
        Query::PageGeometry(_)
        | Query::LinkAt(_)
        | Query::TextAt(_)
        | Query::FieldAt(_)
        | Query::Caret { .. }
        | Query::Offset { .. }
        | Query::FieldSelection { .. }
        | Query::FreeTextAt { .. }
        | Query::Annotation(_)
        | Query::Screen(_)
        | Query::Find(_) => (true, true, true),
        Query::PageCount
        | Query::CurrentPage
        | Query::View
        | Query::Dirty
        | Query::SaveReadsTypingLanguage
        | Query::TimerDue => (false, true, false),
        Query::PageLabel(_) => (false, true, true),
        Query::Text | Query::LogicalSelection | Query::AccessibilityTree => (true, false, false),
        Query::Measure(_) => (true, false, true),
        Query::Outline
        | Query::Layers
        | Query::Attachments
        | Query::ExternalFiles
        | Query::Collection
        | Query::Articles
        | Query::Properties
        | Query::TitleOnThePage
        | Query::Opening
        | Query::Preferences
        | Query::TrustedListReferences
        | Query::Signatures
        | Query::RevocationLocations => (false, false, false),
        Query::Thumbnail(_)
        | Query::AttachmentPreview(_)
        | Query::PrintPage(_)
        | Query::PrintSize(_) => (false, false, true),
    };
    Kind {
        of_the_page,
        ahead,
        particular,
    }
}

/// Whether `query`'s answer comes out of what a page's reading made.
pub(super) const fn is_of_the_page(query: Query<'_>) -> bool {
    kind(query).of_the_page
}

/// Whether `query`'s answer is a picture.
const fn is_a_picture(query: Query<'_>) -> bool {
    matches!(query, Query::Thumbnail(_) | Query::AttachmentPreview(_))
}

/// The last answer to each question.
#[derive(Debug, Default)]
pub(super) struct Held(Vec<Answered>);

impl Held {
    /// The last answer to `query`, whatever has been sent since.
    pub(super) fn last(&self, query: Query<'_>) -> Option<&Reply> {
        self.find(query).map(|kept| &kept.reply)
    }

    /// The answer to `query` as it stands after command number `sent`.
    pub(super) fn current(&self, query: Query<'_>, sent: u64) -> Option<&Reply> {
        self.find(query)
            .filter(|kept| kept.through == Some(sent))
            .map(|kept| &kept.reply)
    }

    fn find(&self, query: Query<'_>) -> Option<&Answered> {
        self.0.iter().find(|kept| kept.question.as_query() == query)
    }

    /// Takes in `answers`, and gives back the questions whose answers it no longer holds. `came` says that
    /// a page which was being read is there now.
    pub(super) fn take(&mut self, answers: Vec<Answered>, came: bool) -> Vec<Question> {
        if came {
            a_page_came(&mut self.0);
        }
        for answer in answers {
            self.0.retain(|kept| kept.question != answer.question);
            self.0.push(answer);
        }
        let mut dropped = self.drop_the_oldest(MOST_PICTURES, is_a_picture);
        dropped.extend(self.drop_the_oldest(MOST_PARTICULAR, |query| kind(query).particular));
        dropped
    }

    /// Drops the oldest answers of those `which` names, but for the last `most`.
    fn drop_the_oldest(&mut self, most: usize, which: fn(Query<'_>) -> bool) -> Vec<Question> {
        let count = self
            .0
            .iter()
            .filter(|kept| which(kept.question.as_query()))
            .count();
        let mut over = count.saturating_sub(most);
        let mut dropped = Vec::new();
        if over > 0 {
            for kept in std::mem::take(&mut self.0) {
                if over > 0 && which(kept.question.as_query()) {
                    over = over.saturating_sub(1);
                    dropped.push(kept.question);
                } else {
                    self.0.push(kept);
                }
            }
        }
        dropped
    }
}

/// The questions a window asked lately, which it will ask again after the next command: they go down
/// behind it, and the answer is there when the window asks.
#[derive(Debug, Default)]
pub(super) struct Lately(Vec<(Question, u64)>);

/// What every window reads after every command, whatever it asked lately.
const ALWAYS: [Query<'static>; 10] = [
    Query::Frame,
    Query::View,
    Query::CurrentPage,
    Query::Selection,
    Query::Highlight,
    Query::Focus,
    Query::Fields,
    Query::Popups,
    Query::Dirty,
    Query::TimerDue,
];

impl Lately {
    /// The window asked `query`, having heard its viewer `heard` times.
    pub(super) fn asked(&mut self, query: Query<'_>, heard: u64) {
        if !kind(query).ahead || ALWAYS.contains(&query) {
            return;
        }
        match self
            .0
            .iter_mut()
            .find(|(question, _)| question.as_query() == query)
        {
            Some((_, at)) => *at = heard,
            None => self.0.push((Question::of(query), heard)),
        }
    }

    /// Forgets what the window has not asked for some time.
    pub(super) fn heard(&mut self, heard: u64) {
        self.0
            .retain(|(_, at)| heard.saturating_sub(*at) < ASKED_AHEAD_FOR);
        let over = self.0.len().saturating_sub(MOST_PARTICULAR);
        self.0.drain(..over);
    }

    /// What goes down behind a command, `pointer` being where that command brings the pointer, where it
    /// does: what was asked of the point before is asked of this one, and what stands under it at all.
    pub(super) fn behind(&self, pointer: Option<(f32, f32)>) -> Vec<Question> {
        let mut questions: Vec<Question> = ALWAYS.into_iter().map(Question::of).collect();
        let mut add = |query: Query<'_>| {
            if !questions
                .iter()
                .any(|question| question.as_query() == query)
            {
                questions.push(Question::of(query));
            }
        };
        if let Some(at) = pointer {
            add(Query::LinkAt(at));
            add(Query::TextAt(at));
            add(Query::FieldAt(at));
        }
        for (question, _) in &self.0 {
            add(match (question.as_query(), pointer) {
                (Query::LinkAt(_), Some(at)) => Query::LinkAt(at),
                (Query::TextAt(_), Some(at)) => Query::TextAt(at),
                (Query::FieldAt(_), Some(at)) => Query::FieldAt(at),
                (Query::FreeTextAt { .. }, Some(at)) => Query::FreeTextAt { at },
                (Query::Annotation(Holding::At(_)), Some(at)) => Query::Annotation(Holding::At(at)),
                (query, _) => query,
            });
        }
        questions
    }
}

/// `reply` in the shape a viewer in this process lends it.
///
/// Three replies are not lent from here: a frame's pages are the seat's own ([`super::pages`]), and
/// [`super::is_owed`] says of the other two why they are never asked for.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per reply of the worker's vocabulary, and the count is that enum's"
)]
pub(super) fn lent(reply: &Reply) -> Answer<'_> {
    match reply {
        Reply::None | Reply::Frame(_) | Reply::Attachments(_) | Reply::PrintPage { .. } => {
            Answer::None
        }
        Reply::Count(count) => Answer::Count(*count),
        Reply::View(view) => Answer::View(*view),
        Reply::Page {
            document,
            index,
            label,
            of,
        } => Answer::Page {
            document: *document,
            index: *index,
            label: label.clone(),
            of: *of,
        },
        Reply::Geometry(geometry) => Answer::Geometry(*geometry),
        Reply::Label(label) => Answer::Label(label.clone()),
        Reply::Link(is) => Answer::Link(*is),
        Reply::OverText(is) => Answer::OverText(*is),
        Reply::Selected { text, quads } => Answer::Selected(Selected {
            text: Cow::Borrowed(text),
            quads: quads.clone(),
        }),
        Reply::Field {
            qualified,
            alternative,
            value,
        } => Answer::Field {
            name: pdf_model::view::FieldName {
                qualified: qualified.clone(),
                alternative: alternative.clone(),
            },
            value: value.clone(),
        },
        Reply::Caret { from, to } => Answer::Caret {
            from: *from,
            to: *to,
        },
        Reply::Offset(offset) => Answer::Offset(*offset),
        Reply::FieldSelection(quads) => Answer::FieldSelection(quads.clone()),
        Reply::FreeText {
            annotation,
            text,
            ink,
        } => Answer::FreeText {
            annotation: *annotation,
            text: text.clone(),
            ink: *ink,
        },
        Reply::Found(occurrences) => Answer::Found(occurrences.clone()),
        Reply::Highlighted(quads) => Answer::Highlighted(quads.clone()),
        Reply::Dirty(is) => Answer::Dirty(*is),
        Reply::SaveReadsTypingLanguage(is) => Answer::SaveReadsTypingLanguage(*is),
        Reply::TimerDue(due) => Answer::TimerDue(*due),
        Reply::Screen(quad) => Answer::Screen(*quad),
        Reply::Annotation { annotation, quad } => Answer::Annotation {
            annotation: *annotation,
            quad: *quad,
        },
        Reply::Focus { object, quad } => Answer::Focus {
            object: *object,
            quad: *quad,
        },
        Reply::LogicalSelection(text) => Answer::LogicalSelection(text.clone()),
        Reply::Reports(pages) => Answer::Reports(
            pages
                .iter()
                .map(|page| PageReports {
                    page: page.page,
                    notes: Cow::Borrowed(&page.notes),
                })
                .collect(),
        ),
        Reply::Readback(pages) => Answer::Readback(
            pages
                .iter()
                .map(|page| PageReadback {
                    page: page.page,
                    shortfall: page.shortfall,
                })
                .collect(),
        ),
        Reply::Text(pages) => Answer::Text(
            pages
                .iter()
                .map(|page| PageText {
                    page: page.page,
                    text: Cow::Borrowed(&page.text),
                })
                .collect(),
        ),
        Reply::TrustedListReferences(places) => {
            Answer::TrustedListReferences(Cow::Borrowed(places))
        }
        Reply::Signatures(sentences) => Answer::Signatures(sentences.clone()),
        Reply::RevocationLocations(wanted) => Answer::RevocationLocations(Cow::Borrowed(wanted)),
        Reply::Outline(outline) => Answer::Outline(outline.clone()),
        Reply::Layers(layers) => Answer::Layers(layers.clone()),
        Reply::ExternalFiles(files) => Answer::ExternalFiles(files.clone()),
        Reply::Collection {
            collection,
            initial,
            order,
        } => Answer::Collection {
            collection: (**collection).clone(),
            initial: initial.clone(),
            order: order.clone(),
        },
        Reply::Articles(threads) => Answer::Articles(threads.clone()),
        Reply::Thumbnail(thumbnail) => Answer::Thumbnail(thumbnail.clone()),
        Reply::Properties {
            information,
            metadata,
        } => Answer::Properties {
            information: (**information).clone(),
            metadata: metadata.clone(),
        },
        Reply::Opening(opening) => Answer::Opening(*opening),
        Reply::Preferences(preferences) => Answer::Preferences((**preferences).clone()),
        Reply::Popups(popups) => Answer::Popups(popups.clone()),
        Reply::Fields(fields) => Answer::Fields(fields.clone()),
        Reply::Accessibility(pages) => Answer::Accessibility(
            pages
                .iter()
                .map(|page| PageStructure {
                    page: page.page,
                    nodes: page.nodes.clone(),
                    widgets: page.widgets.clone(),
                    tagging: page.tagging,
                    drawn: page.drawn.clone(),
                    cut: page.cut,
                })
                .collect(),
        ),
        Reply::PrintSize(size) => Answer::PrintSize(*size),
        Reply::Measured { traced, located } => Answer::Measured {
            traced: (**traced).clone(),
            located: located.clone(),
        },
    }
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;

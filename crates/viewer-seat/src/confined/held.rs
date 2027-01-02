//! The answers a window holds of a viewer that is behind a pipe, and which it will want next.
//!
//! **An answer is lent as long as it is the last one, and is an answer only while it is current.** What a
//! window draws, it draws of the state it was last told, which is the state of the picture that stands
//! ([`Held::last`]); what it decides, it decides of the state after everything it sent
//! ([`Held::current`]). Between the two there is [`crate::NotYet`] (ADR 11569).

use std::borrow::Cow;
use std::sync::Arc;

use pdf_model::view::{Entered, QualifiedName};
use viewer_confined::Reply;
use viewer_confined::wire::Question;
use viewer_core::{
    Answer, Command, Edit, Holding, PageReadback, PageReports, PageStructure, PageText, PrintPage,
    Query, Selected,
};

use super::courier::{Answered, a_page_came, put_in_place};

/// How many answers are held whose question names a place, a page or a word, beside one of each that
/// does not: more than the rows a panel shows at once.
const MOST_PARTICULAR: usize = 256;

/// How many of those are pictures ([`Query::Thumbnail`], [`Query::AttachmentPreview`]), whose size the
/// document chose.
const MOST_PICTURES: usize = 32;

/// How many pages of a print are held: the one that is being drawn and the one after it. A whole job's
/// marks are never held at once (ADR 4797).
const MOST_SHEETS: usize = 2;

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
        Query::LinkAt(_)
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
        // Where a page stands is known of one that is still being read: its size is the page tree's.
        Query::PageLabel(_) | Query::PageGeometry(_) => (false, true, true),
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
        | Query::HiddenAnnotations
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

    /// The answer to `query` where it was given after command number `since`, or later.
    pub(super) fn since(&self, query: Query<'_>, since: u64) -> Option<&Reply> {
        self.find(query)
            .filter(|kept| kept.through.is_some_and(|through| through >= since))
            .map(|kept| &kept.reply)
    }

    /// Whether `query` has been answered since command number `sent`, of a page being read or not.
    pub(super) fn has_heard(&self, query: Query<'_>, sent: u64) -> bool {
        self.find(query)
            .is_some_and(|kept| kept.through.is_none_or(|through| through >= sent))
    }

    fn find(&self, query: Query<'_>) -> Option<&Answered> {
        self.0.iter().find(|kept| kept.question.as_query() == query)
    }

    /// Takes in `answers`, and gives back the questions whose answers it no longer holds. `came` says that
    /// a page which was being read is there now, and `reading` that one still is.
    pub(super) fn take(
        &mut self,
        answers: Vec<Answered>,
        came: bool,
        reading: bool,
    ) -> Vec<Question> {
        if came {
            a_page_came(&mut self.0);
        }
        for answer in answers {
            put_in_place(&mut self.0, answer, reading);
        }
        let mut dropped = self.drop_the_oldest(MOST_PICTURES, is_a_picture);
        dropped.extend(
            self.drop_the_oldest(MOST_SHEETS, |query| matches!(query, Query::PrintPage(_))),
        );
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
pub(super) struct Lately {
    asked: Vec<(Question, u64)>,
    /// The field that was typed in last, and how long what stands in it is, in bytes.
    typed: Option<(QualifiedName, usize)>,
    /// How long that was when the window last asked where the caret is.
    caret_in: Option<usize>,
}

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

/// What a window reads as it takes a document in: how it asks to be shown, the title of its tab and the
/// files it is a collection of. Each is a few objects of the file, and page one is read after them.
const AS_IT_OPENS: [Query<'static>; 4] = [
    Query::Opening,
    Query::Preferences,
    Query::Properties,
    Query::Collection,
];

/// Whether `query` goes down with every exchange.
pub(super) fn is_always_asked(query: Query<'_>) -> bool {
    ALWAYS.contains(&query)
}

impl Lately {
    /// The window asked `query`, having heard its viewer `heard` times.
    pub(super) fn asked(&mut self, query: Query<'_>, heard: u64) {
        if !kind(query).ahead || ALWAYS.contains(&query) {
            return;
        }
        if matches!(query, Query::Caret { .. }) {
            self.caret_in = self.typed.as_ref().map(|(_, length)| *length);
        }
        match self
            .asked
            .iter_mut()
            .find(|(question, _)| question.as_query() == query)
        {
            Some((_, at)) => *at = heard,
            None => self.asked.push((Question::of(query), heard)),
        }
    }

    /// Forgets what the window has not asked for some time.
    pub(super) fn heard(&mut self, heard: u64) {
        self.asked
            .retain(|(_, at)| heard.saturating_sub(*at) < ASKED_AHEAD_FOR);
        let over = self.asked.len().saturating_sub(MOST_PARTICULAR);
        self.asked.drain(..over);
    }

    /// What goes down behind `command`. Where that brings the pointer somewhere, what was asked of the
    /// point before is asked of this one, and what stands under it at all. Where it types, the caret is
    /// asked for as far on as the text has grown, which is where a letter put in or taken out ahead of it
    /// leaves it, and where it was. `held` is how long the value of a field is that was last heard.
    pub(super) fn behind(
        &mut self,
        command: &Command,
        held: impl Fn(&QualifiedName) -> Option<usize>,
    ) -> Vec<Question> {
        let grown = self.grown(command, held);
        let pointer = match command.bare() {
            Command::Pointer { at, .. } => Some(*at),
            _ => None,
        };
        let mut questions: Vec<Question> = ALWAYS.into_iter().map(Question::of).collect();
        let mut add = |query: Query<'_>| {
            if !questions
                .iter()
                .any(|question| question.as_query() == query)
            {
                questions.push(Question::of(query));
            }
        };
        if matches!(command.bare(), Command::Open { .. }) {
            AS_IT_OPENS.into_iter().for_each(&mut add);
        }
        if let Some(at) = pointer {
            add(Query::LinkAt(at));
            add(Query::TextAt(at));
            add(Query::FieldAt(at));
        }
        for (question, _) in &self.asked {
            if let (Query::Caret { at, offset }, Some((before, now))) = (question.as_query(), grown)
            {
                let offset = offset.saturating_add(now).saturating_sub(before);
                add(Query::Caret { at, offset });
            }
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

impl Lately {
    /// How long the text was in which the window last asked for its caret, and how long it is with
    /// `command`, where that types in a field.
    fn grown(
        &mut self,
        command: &Command,
        held: impl Fn(&QualifiedName) -> Option<usize>,
    ) -> Option<(usize, usize)> {
        let Command::Edit(Edit::SetField {
            field,
            value: Entered::Text(text),
        }) = command.bare()
        else {
            return None;
        };
        let on = self.typed.as_ref().is_some_and(|(typed, _)| typed == field);
        let before = self.caret_in.filter(|_| on).or_else(|| held(field));
        if !on {
            self.caret_in = before;
        }
        self.typed = Some((field.clone(), text.len()));
        before.map(|before| (before, text.len()))
    }
}

/// A file carried in the document, as a viewer in this process lists it.
///
/// **Its streams are empty**: what is in a file stays in the worker until a person takes it out
/// ([`viewer_core::Command::Extract`]). What a list shows of the stream is how long it is, and that the
/// worker measured and the dictionary here says (ISO 32000-2 Table 155's `CompressedSize`).
fn listed(file: &viewer_confined::Attachment) -> pdf_model::attachment::Attachment {
    let mut dict = pdf_syntax::Dictionary::default();
    dict.insert(
        pdf_syntax::Name::new(b"Length".to_vec()),
        pdf_syntax::Object::Integer(file.compressed_size),
    );
    pdf_model::attachment::Attachment {
        name: file.name.clone(),
        file_name: file.file_name.clone(),
        description: file.description.clone(),
        media_type: file.media_type.clone(),
        size: file.size,
        created: file.created.clone(),
        modified: file.modified.clone(),
        checksum: file.checksum.clone(),
        relationship: file.relationship.clone(),
        thumbnail: None,
        payload: None,
        stream: Arc::new(pdf_syntax::Stream {
            dict,
            data: pdf_syntax::SharedBytes::default(),
            decryption_failed: false,
        }),
        related: None,
    }
}

/// `reply` in the shape a viewer in this process lends it.
///
/// A frame is not lent from here: its pages are the seat's own ([`super::pages`]).
#[expect(
    clippy::too_many_lines,
    reason = "one arm per reply of the worker's vocabulary, and the count is that enum's"
)]
pub(super) fn lent(reply: &Reply) -> Answer<'_> {
    match reply {
        Reply::None | Reply::Frame(_) => Answer::None,
        Reply::Attachments(files) => Answer::Attachments(files.iter().map(listed).collect()),
        Reply::PrintPage {
            page,
            list,
            glyphs,
            images,
            unmarked_glyphs,
            colours,
            colours_in_srgb,
            tiled_fills,
            target,
            reports,
            fields,
            annotations_lost,
            press,
        } => {
            let mut sheet =
                PrintPage::from_elsewhere(*page, Arc::clone(list), *target, reports.clone());
            sheet.glyphs = Arc::clone(glyphs);
            sheet.images = Arc::clone(images);
            sheet.unmarked_glyphs = *unmarked_glyphs;
            sheet.colours = Arc::clone(colours);
            sheet.colours_in_srgb = *colours_in_srgb;
            sheet.tiled_fills = Arc::clone(tiled_fills);
            sheet.fields.clone_from(fields);
            sheet.annotations_lost.clone_from(annotations_lost);
            sheet.press = press.as_ref().map(|press| press.0.clone());
            Answer::PrintPage(Box::new(sheet))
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
        Reply::HiddenAnnotations(annotations) => Answer::HiddenAnnotations(annotations.clone()),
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

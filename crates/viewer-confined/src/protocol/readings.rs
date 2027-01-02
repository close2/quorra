//! Pages read for a list beside the page: their words, the places of a word, their comments and the page
//! of a small picture, as [`viewer_core::ReadsElsewhere`] has them read.

use std::ops::Range;
use std::sync::Arc;

use pdf_render::{Point, Rect};
use viewer_core::{
    CommentOnPage, CommentsOfPage, Did, EarlierState, HeldBy, Listed, PageWords, PageWordsParts,
    PastEntry, Place, ReadPlace, Step, Thing, Unsearched,
};

use super::crosses::{Crosses, one_of, record};
use super::error::ProtocolError;
use super::wire::{Reader, Writer};
use super::{display_list, panels, steps};

one_of!(Unsearched, "why a page cannot be searched", {
    0 => OnlyPictures,
    1 => NamelessLetters,
});

one_of!(HeldBy, "why a thing done cannot be taken out", {
    0 => Later(at),
    1 => AScript,
    2 => ItsReach,
    3 => NoChange,
    4 => Gone,
});

record!(Did, "what a save did", {
    pages,
    pages_changed,
    notes_added,
    notes_changed,
    notes_removed,
    fields,
    signed,
    about,
});

record!(EarlierState, "a state of a file", { state, at, did });

record!(Listed, "the states of a file", { states, older });

record!(Place, "a place on a page", { page, quads });

record!(PastEntry, "a thing done", {
    at,
    made,
    step,
    page_gone,
    taken_back,
    taken_out,
    held_by,
});

impl Crosses for Step {
    const WHAT: &'static str = "what was done";

    fn put(&self, writer: &mut Writer) {
        steps::encode_step(writer, Some(self));
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        steps::decode_step(reader)?.ok_or(ProtocolError::Unbuildable {
            what: Self::WHAT,
            why: "nothing was",
        })
    }
}

impl Crosses for Thing {
    const WHAT: &'static str = "a thing on a page";

    fn put(&self, writer: &mut Writer) {
        steps::encode_thing(writer, *self);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        steps::decode_thing(reader)
    }
}

impl Crosses for Range<usize> {
    const WHAT: &'static str = "a range of a page's words";

    fn put(&self, writer: &mut Writer) {
        writer.usize(self.start).usize(self.end);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        Ok(reader.usize(Self::WHAT)?..reader.usize(Self::WHAT)?)
    }
}

impl Crosses for PageWords {
    const WHAT: &'static str = "the words of a page";

    fn put(&self, writer: &mut Writer) {
        let PageWordsParts {
            text,
            runs,
            hidden,
            tagged,
            unsearched,
        } = self.parts();
        writer.str(&text);
        runs.put(writer);
        hidden.put(writer);
        tagged.put(writer);
        unsearched.put(writer);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        let parts = PageWordsParts {
            text: Arc::from(reader.string(Self::WHAT)?),
            runs: Crosses::take(reader)?,
            hidden: Crosses::take(reader)?,
            tagged: Crosses::take(reader)?,
            unsearched: Crosses::take(reader)?,
        };
        Self::from_parts(parts).ok_or(ProtocolError::Unbuildable {
            what: Self::WHAT,
            why: "a range of them is none of the text, or is out of order",
        })
    }
}

impl Crosses for CommentOnPage {
    const WHAT: &'static str = "a comment";

    fn put(&self, writer: &mut Writer) {
        let Self {
            annotation,
            kind,
            marked_in_file,
            note,
            title,
            text,
            modified,
            colour,
            marked,
            replies,
        } = self;
        annotation.put(writer);
        kind.put(writer);
        marked_in_file.put(writer);
        note.put(writer);
        for text in [title, text, modified, marked] {
            text.put(writer);
        }
        writer.option_numbers(colour.as_ref().map(<[f32; 3]>::as_slice));
        panels::encode_replies(writer, replies);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        let (annotation, kind) = (Crosses::take(reader)?, Crosses::take(reader)?);
        let (marked_in_file, note) = (Crosses::take(reader)?, Crosses::take(reader)?);
        let (title, text) = (Crosses::take(reader)?, Crosses::take(reader)?);
        let (modified, marked) = (Crosses::take(reader)?, Crosses::take(reader)?);
        Ok(Self {
            annotation,
            kind,
            marked_in_file,
            note,
            title,
            text,
            modified,
            colour: reader.option_colour("a comment's colour")?,
            marked,
            replies: panels::decode_replies(reader)?,
        })
    }
}

impl Crosses for CommentsOfPage {
    const WHAT: &'static str = "the comments of a page";

    fn put(&self, writer: &mut Writer) {
        writer.usize(self.page).usize(self.more);
        self.comments.put(writer);
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        let (page, more) = (reader.usize(Self::WHAT)?, reader.usize(Self::WHAT)?);
        let what = "a comment of a page";
        let most = pdf_model::popup::MOST_ON_A_PAGE;
        let comments = reader.list_of_at_most(what, most, CommentOnPage::take)?;
        Ok(Self::from_elsewhere(page, comments, more))
    }
}

/// Writes the page of a small picture. Nothing where its marks are a list that does not cross: then there
/// is no picture, as for a page that cannot be drawn.
pub(super) fn encode_picture(writer: &mut Writer, picture: Option<&ReadPlace>) {
    let marks =
        picture.and_then(|picture| Some((picture, display_list::encode(&picture.list).ok()?)));
    writer.bool(marks.is_some());
    if let Some((picture, marks)) = marks {
        writer.bytes(&marks);
        let at = picture
            .at
            .map(|at| [at.min.x, at.min.y, at.max.x, at.max.y]);
        writer.option_numbers(at.as_ref().map(<[f32; 4]>::as_slice));
    }
}

/// [`encode_picture`] read back.
pub(super) fn decode_picture(reader: &mut Reader<'_>) -> Result<Option<ReadPlace>, ProtocolError> {
    if !reader.bool("whether a page can be pictured")? {
        return Ok(None);
    }
    let marks = reader.bytes("a pictured page's marks")?;
    let mut shared = display_list::Shared::default();
    Ok(Some(ReadPlace {
        list: display_list::decode_sharing_within(reader, marks, &mut shared)?,
        at: reader
            .option_rect("a place on a pictured page")?
            .map(|[x0, y0, x1, y1]| Rect::from_corners(Point::new(x0, y0), Point::new(x1, y1))),
    }))
}

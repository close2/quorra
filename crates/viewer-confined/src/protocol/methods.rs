//! The questions [`crate::Method`] shares one frame for, and their answers.
//!
//! A question is the name of the answer the host holds, or 0, and what is asked. An answer is a byte that
//! says whether that one still stands, and where it does not, the answer. A page that is read on a thread
//! of the worker's is neither until it is read ([`ANSWERED_LATER`]).

use std::sync::Arc;

use viewer_core::{DocumentId, Holding, Matching, PictureOf, PlaceInTheFile, SignatureMark};

use super::crosses::{Crosses, one_of, record};
use super::error::ProtocolError;
use super::readings::{decode_picture, encode_picture};
use super::wire::{Reader, Writer};
use crate::by_method::name_of;
use crate::{Answered, Method, Past, Under};

/// The answer the host holds still stands.
const STILL_STANDS: u8 = 0;
/// The answer follows.
const ANSWERED: u8 = 1;
/// It is being read.
const ANSWERED_LATER: u8 = 2;

/// The most characters of a word that is looked for: [`viewer_core::Query::Find`] has no bound of its own,
/// and this is asked of every page.
const MOST_OF_A_NEEDLE: usize = 4096;

/// The discriminants of [`Method`].
mod method_kind {
    pub(super) const STANDING: u8 = 0;
    pub(super) const ABOUT: u8 = 1;
    pub(super) const PAST: u8 = 2;
    pub(super) const EARLIER_STATES: u8 = 3;
    pub(super) const SHOWN_AT: u8 = 4;
    pub(super) const SIGNATURE_MARKS: u8 = 5;
    pub(super) const REFUSES: u8 = 6;
    pub(super) const UNDER: u8 = 7;
    pub(super) const NOTE_SAYS: u8 = 8;
    pub(super) const MATCH_AS: u8 = 9;
    pub(super) const WORDS: u8 = 10;
    pub(super) const PLACES: u8 = 11;
    pub(super) const COMMENTS: u8 = 12;
    pub(super) const PICTURE: u8 = 13;
    pub(super) const PAGE_NAMES: u8 = 14;
}

impl Crosses for PlaceInTheFile {
    const WHAT: &'static str = "a place of the file";

    fn put(&self, writer: &mut Writer) {
        match self {
            Self::Area(page, area) => {
                writer.u8(0).usize(*page);
                [area.min.x, area.min.y, area.max.x, area.max.y].put(writer);
            }
            Self::Page(page) => {
                writer.u8(1).usize(*page);
            }
            Self::Box(annotation) => {
                writer.u8(2).object(*annotation);
            }
        }
    }

    fn take(reader: &mut Reader<'_>) -> Result<Self, ProtocolError> {
        use pdf_render::{Point, Rect};
        Ok(match reader.u8(Self::WHAT)? {
            0 => {
                let page = reader.usize(Self::WHAT)?;
                let [x0, y0, x1, y1] = reader.rect(Self::WHAT)?;
                let area = Rect::from_corners(Point::new(x0, y0), Point::new(x1, y1));
                Self::Area(page, area)
            }
            1 => Self::Page(reader.usize(Self::WHAT)?),
            2 => Self::Box(reader.object(Self::WHAT)?),
            value => {
                return Err(ProtocolError::Unrecognised {
                    what: Self::WHAT,
                    value: value.into(),
                });
            }
        })
    }
}

one_of!(Holding, "what is held", {
    0 => At(point),
    1 => Object(object),
});

one_of!(PictureOf, "what a small picture is of", {
    0 => Step(document, at),
    1 => FirstPage(document),
    2 => Page(document, page),
});

record!(Matching, "how a word is looked for", { whole_words, same_capitals });

record!(Past, "what was done to a document", { count, entries });

record!(Under, "what is under the pointer", { link, address, signature });

/// Writes `method`, where the answer called `known` is held.
pub(crate) fn encode_method(method: &Method, known: u64) -> Vec<u8> {
    use method_kind as k;
    let mut writer = Writer::of_a_few_bytes();
    writer.u64(known);
    let mut of = |kind: u8, document: &DocumentId| {
        writer.u8(kind).document(*document);
    };
    match method {
        Method::Standing(document) => of(k::STANDING, document),
        Method::About(document) => of(k::ABOUT, document),
        Method::Past(document) => of(k::PAST, document),
        Method::EarlierStates(document) => of(k::EARLIER_STATES, document),
        Method::PageNames(document) => of(k::PAGE_NAMES, document),
        Method::ShownAt(place) => {
            writer.u8(k::SHOWN_AT);
            place.put(&mut writer);
        }
        Method::SignatureMarks => {
            writer.u8(k::SIGNATURE_MARKS);
        }
        Method::Refuses(operation, annotation) => {
            writer.u8(k::REFUSES);
            operation.put(&mut writer);
            annotation.put(&mut writer);
        }
        Method::Under(holding) => {
            writer.u8(k::UNDER);
            holding.put(&mut writer);
        }
        Method::NoteSays(note) => {
            writer.u8(k::NOTE_SAYS).object(*note);
        }
        Method::MatchAs(matching) => {
            writer.u8(k::MATCH_AS);
            matching.put(&mut writer);
        }
        Method::Words(page) => {
            writer.u8(k::WORDS).usize(*page);
        }
        Method::Places {
            page,
            needle,
            matching,
        } => {
            writer.u8(k::PLACES).usize(*page).str(needle);
            matching.put(&mut writer);
        }
        Method::Comments(page) => {
            writer.u8(k::COMMENTS).usize(*page);
        }
        Method::Picture(what) => {
            writer.u8(k::PICTURE);
            what.put(&mut writer);
        }
        // Frames of their own, which `Method::payload` writes.
        Method::UndoAndRedo(_) | Method::Allowed(_) | Method::MarkedPages(_) => {}
    }
    writer.finish()
}

/// [`encode_method`] read back: what is asked, and the name of the answer that is held.
pub(crate) fn decode_method(bytes: &[u8]) -> Result<(Method, u64), ProtocolError> {
    use method_kind as k;
    let what = "what a window asks";
    let mut reader = Reader::new(bytes);
    let known = reader.u64("the name of an answer")?;
    let method = match reader.u8(what)? {
        k::STANDING => Method::Standing(reader.document(what)?),
        k::ABOUT => Method::About(reader.document(what)?),
        k::PAST => Method::Past(reader.document(what)?),
        k::EARLIER_STATES => Method::EarlierStates(reader.document(what)?),
        k::PAGE_NAMES => Method::PageNames(reader.document(what)?),
        k::SHOWN_AT => Method::ShownAt(Crosses::take(&mut reader)?),
        k::SIGNATURE_MARKS => Method::SignatureMarks,
        k::REFUSES => Method::Refuses(Crosses::take(&mut reader)?, Crosses::take(&mut reader)?),
        k::UNDER => Method::Under(Crosses::take(&mut reader)?),
        k::NOTE_SAYS => Method::NoteSays(reader.object(what)?),
        k::MATCH_AS => Method::MatchAs(Crosses::take(&mut reader)?),
        k::WORDS => Method::Words(reader.usize(what)?),
        k::PLACES => {
            let page = reader.usize(what)?;
            let what = "a word that is looked for";
            let needle = reader.string(what)?;
            let claimed = needle.chars().count();
            if claimed > MOST_OF_A_NEEDLE {
                return Err(ProtocolError::Impossible {
                    what,
                    claimed,
                    most: MOST_OF_A_NEEDLE,
                });
            }
            Method::Places {
                page,
                needle: Arc::from(needle),
                matching: Crosses::take(&mut reader)?,
            }
        }
        k::COMMENTS => Method::Comments(reader.usize(what)?),
        k::PICTURE => Method::Picture(Crosses::take(&mut reader)?),
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: value.into(),
            });
        }
    };
    reader.end(what)?;
    Ok((method, known))
}

/// What the worker writes for `answer`, where the host holds the one called `known`.
pub(crate) fn encode_answered(answer: &Answered, known: u64) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.u8(ANSWERED);
    match answer {
        Answered::Standing(standing) => standing.put(&mut writer),
        Answered::About(about) => about.put(&mut writer),
        Answered::Past(past) => past.put(&mut writer),
        Answered::EarlierStates(listed) => listed.put(&mut writer),
        Answered::PageNames(names) => {
            writer.strings(names);
        }
        Answered::ShownAt(corners) => corners.put(&mut writer),
        Answered::SignatureMarks(marks) => {
            writer.usize(marks.len());
            for mark in marks.iter() {
                mark.put(&mut writer);
            }
        }
        Answered::Refuses(refuses) => refuses.put(&mut writer),
        Answered::Under(under) => under.put(&mut writer),
        Answered::NoteSays(text) => text.put(&mut writer),
        Answered::Words(words) => words.put(&mut writer),
        Answered::Places(places) => places.put(&mut writer),
        Answered::Comments(comments) => comments.put(&mut writer),
        Answered::Picture(picture) => encode_picture(&mut writer, picture.as_deref()),
        Answered::Later => return vec![ANSWERED_LATER],
        // Said without a word, or in a frame of its own.
        Answered::MatchesSo
        | Answered::UndoAndRedo(_)
        | Answered::Allowed(_)
        | Answered::MarkedPages(_) => {}
    }
    let written = writer.finish();
    if known != 0 && name_of(body_of_answered(&written)) == known {
        return still_stands();
    }
    written
}

/// What the worker writes where the answer the host holds still stands.
pub(crate) fn still_stands() -> Vec<u8> {
    vec![STILL_STANDS]
}

/// What of an answer's bytes it is called by.
pub(crate) fn body_of_answered(bytes: &[u8]) -> &[u8] {
    bytes.get(1..).unwrap_or_default()
}

/// [`encode_answered`] read back as the answer to `method`, or `None` where the one that is held stands.
pub(crate) fn decode_answered(
    method: &Method,
    bytes: &[u8],
) -> Result<Option<Answered>, ProtocolError> {
    let what = "what a window asked";
    let mut reader = Reader::new(bytes);
    match reader.u8(what)? {
        STILL_STANDS => {
            reader.end(what)?;
            return Ok(None);
        }
        ANSWERED => {}
        ANSWERED_LATER => {
            reader.end(what)?;
            return Ok(Some(Answered::Later));
        }
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: value.into(),
            });
        }
    }
    let r = &mut reader;
    let answer = match method {
        Method::Standing(_) => Answered::Standing(Arc::new(Crosses::take(r)?)),
        Method::About(_) => Answered::About(Arc::new(Crosses::take(r)?)),
        Method::Past(_) => Answered::Past(Arc::new(Crosses::take(r)?)),
        Method::EarlierStates(_) => Answered::EarlierStates(Arc::new(Crosses::take(r)?)),
        Method::PageNames(_) => Answered::PageNames(Arc::from(Vec::<String>::take(r)?)),
        Method::ShownAt(_) => Answered::ShownAt(Crosses::take(r)?),
        Method::SignatureMarks => {
            Answered::SignatureMarks(Arc::from(Vec::<SignatureMark>::take(r)?))
        }
        Method::Refuses(..) => Answered::Refuses(Crosses::take(r)?),
        Method::Under(_) => Answered::Under(Crosses::take(r)?),
        Method::NoteSays(_) => Answered::NoteSays(Crosses::take(r)?),
        Method::MatchAs(_) => Answered::MatchesSo,
        Method::Words(_) => Answered::Words(Crosses::take(r)?),
        Method::Places { .. } => Answered::Places(Crosses::take(r)?),
        Method::Comments(_) => Answered::Comments(Crosses::take(r)?),
        Method::Picture(_) => Answered::Picture(decode_picture(r)?.map(Arc::new)),
        Method::UndoAndRedo(_) | Method::Allowed(_) | Method::MarkedPages(_) => {
            return Err(ProtocolError::Unbuildable {
                what,
                why: "it is answered in a frame of its own",
            });
        }
    };
    reader.end(what)?;
    Ok(Some(answer))
}

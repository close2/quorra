//! `optimize --draw-heavy` — a page whose painting is what makes the file large, drawn (ADR 11056
//! point 4, ADR 11141).
//!
//! A map or a drawing may take millions of path instructions (ISO 32000-2 §8.5) for a page that a
//! screen shows in a few million dots. Packing them again takes a tenth off; drawn, such a page
//! may take a fiftieth. So where a person asks for it, the picture this reader draws of those
//! paths stands in their place, under the bounds `doc/scope-ratifications.md` states:
//!
//! - **weighed, never guessed**: the paths and their picture are both packed as they would be
//!   written, and the picture is taken only where it is less than half ([`MOST_OF_THE_PAINT`]);
//! - **only the paths**, wherever that can be shown to look the same: letters, photographs and
//!   clips stay the producer's, and the picture lies in the place of what it shows, its dots on
//!   the page's own grid;
//! - **checked**: the page is drawn before and after, at the picture's own resolution, and a dot
//!   that moved by more than [`MOST_DIFFERENCE`] is one too many. The next way is then tried: all
//!   the paths of the page as one picture beneath its letters, and after that the page whole, with
//!   its characters over it in §9.3.6's text rendering mode 3;
//! - **not at all** where this reader reports that it could not draw something of the page, or
//!   where a spot colour, overprint or optional content is in what would be drawn: a picture has
//!   one colour a dot, and no layers.
//!
//! What it costs is said beside each page: its lines no longer stay sharp when enlarged, and they
//! cannot be taken out or edited.

mod page;
mod painting;
mod picture;
mod programs;

use std::collections::BTreeMap;

use pdf_model::Pages;
use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId};
use pdf_syntax::serialize::{Edits, Streams};

use crate::Budget;
use crate::json::Value;

/// The resolution where a caller states none, in dots an inch: ADR 11056's, of 150, 200 and 300.
pub const DOTS: u16 = 200;

/// The fewest dots an inch a page is drawn at, under which letters drawn as paths cannot be read.
pub const FEWEST_DOTS: u16 = 72;

/// The most: twice what an office printer resolves of a grey picture.
pub const MOST_DOTS: u16 = 600;

/// The least the paths of a page take, packed, for the page to be called heavy: 200 kB. Under
/// that a page is no larger than one photograph, and nothing is gained worth the loss.
pub const HEAVY: usize = 200_000;

/// The picture is taken where it takes less than one part in this many of what the paths take.
pub const MOST_OF_THE_PAINT: usize = 2;

/// How far one of a dot's three colours may move before the dot is a different one, of 255.
///
/// A picture that covers partly is blended once more than the marks it was drawn from, and each
/// blend rounds; sixteen is what no eye tells apart in one dot and no lost mark stays under, unless
/// it was that faint.
pub const MOST_DIFFERENCE: u8 = 16;

/// How a heavy page was drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    /// Its paths, as so many pictures; everything else stayed.
    Paths {
        /// How many pictures.
        pictures: usize,
    },
    /// The whole page, as one picture, with its characters over it unseen.
    Whole {
        /// How many pieces of text were left out because nobody saw them on the page.
        hidden: usize,
    },
}

/// One heavy page, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeavyPage {
    /// The page, counted from 1.
    pub page: usize,
    /// How many instructions it is painted with.
    pub instructions: usize,
    /// How many bytes its painting takes, packed.
    pub before: usize,
    /// How many it takes, or would take, with the pictures; `None` where none was made.
    pub after: Option<usize>,
    /// How it was drawn, or why it stays as it is.
    pub outcome: Result<Drawn, String>,
}

impl HeavyPage {
    /// The line said of the page, with what drawing it costs.
    #[must_use]
    pub fn sentence(&self, dots: u16) -> String {
        let Self {
            page,
            instructions,
            before,
            ..
        } = self;
        let before = size(*before);
        let after = self.after.map_or_else(String::new, size);
        match &self.outcome {
            Ok(drawn) => {
                let how = match drawn {
                    Drawn::Paths { pictures: 1 } => "its paths as one picture".to_owned(),
                    Drawn::Paths { pictures } => format!("its paths as {pictures} pictures"),
                    Drawn::Whole { hidden: 0 } => {
                        "the whole page as a picture, its words over it unseen".to_owned()
                    }
                    Drawn::Whole { hidden } => format!(
                        "the whole page as a picture, its words over it unseen less {hidden} \
                         pieces of text that could not be seen on the page"
                    ),
                };
                format!(
                    "page {page} ({instructions} instructions), {how} at {dots} dots an inch: \
                     {before} becomes {after}. Its lines no longer stay sharp when enlarged, and \
                     cannot be taken out or edited"
                )
            }
            Err(why) => {
                format!("page {page} ({instructions} instructions, {before}) stays: {why}")
            }
        }
    }

    /// The same for the JSON report.
    pub(crate) fn to_json(&self) -> Value {
        let mut fields = vec![
            ("page".to_owned(), Value::count(self.page)),
            ("instructions".to_owned(), Value::count(self.instructions)),
            ("bytes_before".to_owned(), Value::count(self.before)),
            (
                "bytes_after".to_owned(),
                self.after.map_or(Value::Null, Value::count),
            ),
        ];
        let drawn = match &self.outcome {
            Ok(Drawn::Paths { pictures }) => {
                fields.push(("pictures".to_owned(), Value::count(*pictures)));
                Value::text("paths")
            }
            Ok(Drawn::Whole { hidden }) => {
                fields.push(("hidden_text_left_out".to_owned(), Value::count(*hidden)));
                Value::text("page")
            }
            Err(why) => {
                fields.push(("stays".to_owned(), Value::text(why)));
                Value::Null
            }
        };
        fields.push(("drawn".to_owned(), drawn));
        Value::Object(fields)
    }
}

/// A number of bytes as a person reads it.
#[must_use]
pub fn size(bytes: usize) -> String {
    let tenths = |unit: usize| {
        let tenths = bytes
            .saturating_mul(10)
            .saturating_add(unit / 2)
            .checked_div(unit)
            .unwrap_or(0);
        format!("{}.{}", tenths / 10, tenths % 10)
    };
    if bytes >= 1_000_000 {
        format!("{} MB", tenths(1_000_000))
    } else if bytes >= 1000 {
        format!("{} kB", tenths(1000))
    } else {
        format!("{bytes} bytes")
    }
}

/// What drawing a document's heavy pages comes to.
#[derive(Debug, Default)]
pub(crate) struct Heavy {
    /// The pages drawn, each the page's object and its new ones, in the source's numbering.
    pub(crate) edits: Edits,
    /// Every heavy page, in order.
    pub(crate) pages: Vec<HeavyPage>,
}

/// Draws the heavy pages of a document at `dots` an inch.
///
/// `edits` are what the rewrite already changes; a page both change is written with both.
pub(crate) fn draw(
    document: &Document,
    dots: u16,
    streams: Streams,
    budget: &Budget,
    edits: &Edits,
) -> Heavy {
    let pages = Pages::new(document);
    let every = pages.every();
    let mut shared: BTreeMap<ObjectId, usize> = BTreeMap::new();
    for page in every.iter().flatten() {
        for id in page::streams_of(document, page) {
            let uses = shared.entry(id).or_insert(0);
            *uses = uses.saturating_add(1);
        }
    }
    let mut desk = page::Desk::new(document, dots, streams, budget, shared);
    let mut heavy = Heavy::default();
    for (index, page) in every.iter().enumerate() {
        let Some(page) = page else {
            continue;
        };
        let Some(done) = desk.page(page) else {
            continue;
        };
        if let (Some(written), Some(id)) = (done.written, page.id) {
            // not a repair: a page the rewrite does not change otherwise is the document's own.
            let stated = edits.get(&id).cloned().unwrap_or_else(|| document.get(id));
            if let Object::Dictionary(mut dict) = stated {
                for (key, value) in written.entries {
                    dict.insert(key, value);
                }
                heavy.edits.insert(id, Object::Dictionary(dict));
                heavy.edits.extend(written.objects);
            }
        }
        heavy.pages.push(HeavyPage {
            page: index.saturating_add(1),
            instructions: done.instructions,
            before: done.before,
            after: done.after,
            outcome: done.outcome,
        });
    }
    heavy
}

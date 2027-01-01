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
//!
//! The lesser losses, each asked for by its own word, are beneath this module: fewer dots for
//! pictures ([`dots`]), fewer digits for the numbers of paths ([`shorten`]), and as little of both as
//! a size takes ([`at_most`]).

pub mod at_most;
mod digits;
pub mod dots;
mod eye;
pub mod facts;
mod page;
mod painting;
mod picture;
mod programs;
mod samples;
pub mod shorten;
mod uses;

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_model::Pages;
use pdf_syntax::object::{Name, Object, ObjectId};
use pdf_syntax::serialize::{Edits, Streams, flate_encode};
use pdf_syntax::{Document, Supplement};

use crate::Budget;
use crate::json::Value;

/// The resolution where a caller states none, in dots an inch: ADR 11056's, of 150, 200 and 300.
pub const DOTS: u16 = 200;

/// The fewest dots an inch a page is drawn at, under which letters drawn as paths cannot be read.
pub const FEWEST_DOTS: u16 = 72;

/// The most: twice what an office printer resolves of a grey picture.
pub const MOST_DOTS: u16 = 600;

/// The deflate level where the caller has the file's streams carried as they are: the serializer's
/// own default.
const LEVEL: u32 = 9;

/// How hard to pack what is written anew.
fn level(streams: Streams) -> u32 {
    match streams {
        Streams::Recompress { level } => level,
        Streams::Carry => LEVEL,
    }
}

/// What a content takes in the file.
fn packed(content: &[u8], level: u32) -> usize {
    flate_encode(content, level).map_or(content.len(), |packed| packed.len().min(content.len()))
}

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

/// What was lost and what was tried, for the JSON report.
pub(crate) fn to_json(
    heavy: &[HeavyPage],
    pictures: &[dots::PictureDone],
    paths: Option<&shorten::Shortened>,
    tried: &[at_most::Tried],
) -> [(String, Value); 4] {
    [
        (
            "heavy_pages".to_owned(),
            Value::Array(heavy.iter().map(HeavyPage::to_json).collect()),
        ),
        (
            "pictures".to_owned(),
            Value::Array(pictures.iter().map(dots::PictureDone::to_json).collect()),
        ),
        (
            "paths".to_owned(),
            paths.map_or(Value::Null, shorten::Shortened::to_json),
        ),
        (
            "tried".to_owned(),
            Value::Array(tried.iter().map(at_most::Tried::to_json).collect()),
        ),
    ]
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

/// What may be lost of the pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PictureLoss {
    /// Nothing.
    #[default]
    Nothing,
    /// What a person stated.
    Stated(dots::PicturePlan),
    /// As much as it takes for the file to be at most so many bytes, and no more ([`at_most`]).
    ToFit(u64),
}

/// What a person allows a rewrite to lose, and what has been worked out about the document for it:
/// kept, so that a second rewrite of the same document pays for none of it again.
pub(crate) struct Losses<'a> {
    /// The dots an inch the heavy pages are drawn at, where they are.
    pub(crate) draw_heavy: Option<u16>,
    /// What is lost of the pictures, where anything is.
    pub(crate) pictures: Option<dots::PicturePlan>,
    /// Whether the numbers of paths lose digits.
    pub(crate) paths: bool,
    /// The ceilings the pages are drawn under.
    pub(crate) budget: &'a Budget,
    /// The heavy pages, once drawn: with their paths' own numbers, and with shorter ones.
    drawn: [OnceCell<Heavy>; 2],
    /// The paths with shorter numbers, once written.
    shortened: OnceCell<shorten::Shortening>,
    /// The pictures, once every page has been read for where they stand.
    album: OnceCell<dots::Album<'a>>,
}

impl<'a> Losses<'a> {
    /// Nothing worked out yet.
    pub(crate) const fn new(
        draw_heavy: Option<u16>,
        pictures: Option<dots::PicturePlan>,
        paths: bool,
        budget: &'a Budget,
    ) -> Self {
        Self {
            draw_heavy,
            pictures,
            paths,
            budget,
            drawn: [OnceCell::new(), OnceCell::new()],
            shortened: OnceCell::new(),
            album: OnceCell::new(),
        }
    }

    /// The paths with shorter numbers, where they are to be.
    ///
    /// `edits` are what the rewrite already changes, and none of that is touched.
    pub(crate) fn shortened(
        &self,
        document: &Document,
        streams: Streams,
        edits: &Edits,
    ) -> Option<&shorten::Shortening> {
        self.paths.then(|| {
            self.shortened
                .get_or_init(|| shorten::shorten(document, streams, self.budget, edits))
        })
    }

    /// Whether the paths were read and none became shorter.
    pub(crate) fn saves_no_digits(&self) -> bool {
        self.shortened
            .get()
            .is_some_and(|shortened| shortened.edits.is_empty())
    }

    /// The heavy pages, drawn over what `edits` already change; none where they are not to be.
    ///
    /// A page is weighed with its shorter numbers, where it has them: one that is no longer heavy
    /// with those need not be drawn.
    pub(crate) fn heavy(&self, document: &Document, streams: Streams, edits: &Edits) -> Heavy {
        let Some(dots) = self.draw_heavy else {
            return Heavy::default();
        };
        let [plain, over_shorter] = &self.drawn;
        let shorter = self
            .shortened(document, streams, edits)
            .filter(|shorter| !shorter.edits.is_empty());
        let Some(shorter) = shorter else {
            return plain
                .get_or_init(|| draw(document, dots, streams, self.budget, edits, BTreeSet::new()))
                .clone();
        };
        over_shorter
            .get_or_init(|| {
                let packed = shorter.edits.keys().copied().collect();
                let shorter = document.supplemented(Some(Arc::new(Supplement::over(
                    document.supplement().map(Arc::as_ref),
                    shorter.edits.clone(),
                ))));
                draw(&shorter, dots, streams, self.budget, edits, packed)
            })
            .clone()
    }

    /// The document's pictures.
    pub(crate) fn album(&self, document: &'a Document, streams: Streams) -> &dots::Album<'a> {
        self.album
            .get_or_init(|| dots::Album::of(document, streams))
    }
}

/// Whether a page may be heavy: whether its painting takes as much as [`HEAVY`] as it is stored. None
/// has to be read for it.
pub(crate) fn may_be_heavy(document: &Document, budget: &Budget) -> bool {
    let desk = page::Desk::new(document, DOTS, Streams::DEFAULT, budget, BTreeMap::new());
    let pages = Pages::new(document);
    let every = pages.every();
    every
        .iter()
        .flatten()
        .any(|page| desk.as_stored(page) >= HEAVY)
}

/// What drawing a document's heavy pages comes to.
#[derive(Debug, Default, Clone)]
pub(crate) struct Heavy {
    /// The pages drawn, each the page's object and its new ones, in the source's numbering.
    pub(crate) edits: Edits,
    /// Every heavy page, in order.
    pub(crate) pages: Vec<HeavyPage>,
}

/// Draws the heavy pages of a document at `dots` an inch.
///
/// `edits` are what the rewrite already changes; a page both change is written with both.
/// `packed` are the streams that were packed at the level of `streams` a moment ago.
pub(crate) fn draw(
    document: &Document,
    dots: u16,
    streams: Streams,
    budget: &Budget,
    edits: &Edits,
    packed: BTreeSet<ObjectId>,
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
    let mut desk = page::Desk::new(document, dots, streams, budget, shared).with_packed(packed);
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

/// Why nothing of a document becomes a picture of a screen's colours: it is made for a printing
/// condition whose colours are not red, green and blue (§14.11.5).
pub(crate) fn press(document: &Document) -> Option<String> {
    let root = document.resolve(document.trailer().get("Root")?);
    let intents = document.get_key(root.as_dict()?, "OutputIntents");
    for intent in intents.as_array().unwrap_or_default() {
        let intent = document.resolve(intent);
        let Some(intent) = intent.as_dict() else {
            continue;
        };
        let profile = document.get_key(intent, "DestOutputProfile");
        let components = profile
            .as_stream()
            .and_then(|profile| document.integer_key(&profile.dict, "N"));
        let kind = document.get_key(intent, "S");
        let is_print = kind.as_name().map(Name::as_bytes) == Some(b"GTS_PDFX");
        if components.map_or(is_print, |components| components != 3) {
            return Some(
                "the file states the press its colours are for (OutputIntents), and a picture's \
                 are a screen's"
                    .to_owned(),
            );
        }
    }
    None
}

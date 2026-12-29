//! `optimize --images downsample=…` — pictures with no more dots than the page can show (ADR 11056
//! point 6, ADR 11142).
//!
//! A photograph of 4000 dots across that stands 8 cm wide on its page has 1270 dots an inch, where
//! an office printer shows some 200 of them. How many it has is a question about the page and not
//! about the picture (ISO 32000-2 §8.9.5.1), so [`pdf_model::content::place_pictures`] asks the
//! page's own reading for the matrix of every `Do` (§8.3.3).
//!
//! - **The largest use counts.** One picture may stand on forty pages, and is written once.
//! - **Where a use cannot be known, it stays**, and the reason is said: a form that no page draws, a
//!   button's other face, a page that could not be read to its end.
//! - **What a mean would spoil stays**: pictures of one bit, a colour key (§8.9.6.4), amounts of a
//!   named ink.
//! - **Colours mixed with their mask's** (`/Matte`, §11.6.5.2) go with that mask, both on one grid,
//!   as Table 143 asks of them.
//! - **A picture keeps its colour space**, its `/Decode` and its mask; only `grey` changes the first.
//! - **It is replaced only by something smaller** than its producer's bytes.
//!
//! A soft mask is a picture on a grid of its own. It has the size of the picture it belongs to, is
//! judged by its own dots, and is always packed without loss: a ring along the edge of a cut-out is
//! seen at once.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::Pages;
use pdf_model::content::{FontCache, place_pictures};
use pdf_sandbox::{DctComponents, DctParameters};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::{Edits, Streams, flate_encode};

use super::picture::{Part, image};
use super::samples::{Cover, Samples, Space, codec, read, space_of};
use super::size;
use crate::json::Value;
use crate::optimize::MAX_WALK_DEPTH;

/// The JPEG quality where a caller states none.
pub const QUALITY: u8 = 80;

/// The fewest dots an inch a caller may ask for: under it words in a picture cannot be read.
pub const FEWEST: u16 = 36;

/// The most: past it no printer shows a difference in a picture with shades.
pub const MOST: u16 = 2400;

/// How many dots a picture may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FewerDots {
    /// The dots an inch a picture is brought to.
    pub dots: u16,
    /// Only pictures with more than this many are touched: to go from 160 to 150 costs sharpness
    /// and gains nothing.
    pub above: u16,
}

impl FewerDots {
    /// `dots`, for pictures with more than half as many again.
    #[must_use]
    pub const fn to(dots: u16) -> Self {
        Self {
            dots,
            above: dots.saturating_add(dots / 2),
        }
    }
}

/// What a person allows to be lost of the pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PicturePlan {
    /// Fewer dots, where a picture has more than the page can show.
    pub fewer: Option<FewerDots>,
    /// The JPEG quality, 1 to 100. Stated, it is given to pictures without loss too, each on its own
    /// grid, as [`crate::optimize_images`] does; unstated, only what is changed anyway is written
    /// at [`QUALITY`].
    pub quality: Option<u8>,
    /// Whether pictures in colour become grey.
    pub grey: bool,
}

impl PicturePlan {
    /// The plan as `--images` takes it.
    #[must_use]
    pub fn setting(&self) -> String {
        let mut words = Vec::new();
        if let Some(FewerDots { dots, above }) = self.fewer {
            words.push(format!("downsample={dots},above={above}"));
        }
        if let Some(quality) = self.quality {
            words.push(format!("quality={quality}"));
        }
        if self.grey {
            words.push("grey".to_owned());
        }
        words.join(",")
    }

    /// The quality a picture that is changed is written at.
    fn written_at(self) -> u8 {
        self.quality.unwrap_or(QUALITY)
    }
}

/// The settings that are tried and weighed, the least loss first: what a good printer shows of a
/// photograph, what an office printer shows, what a screen shows, and the least that is still read.
pub const STEPS: [PicturePlan; 4] = [step(300, 85), step(200, 80), step(150, 80), step(110, 70)];

/// One of [`STEPS`].
const fn step(dots: u16, quality: u8) -> PicturePlan {
    PicturePlan {
        fewer: Some(FewerDots::to(dots)),
        quality: Some(quality),
        grey: false,
    }
}

/// What a picture became.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Made {
    /// It is written anew.
    Smaller {
        /// How many columns it has now.
        width: usize,
        /// How many rows.
        height: usize,
        /// How many bytes it takes now.
        bytes: usize,
        /// Whether it lost its colour.
        grey: bool,
        /// Whether it is a JPEG now.
        jpeg: bool,
    },
    /// Nothing of the plan asks anything of it.
    Fits,
    /// It stays, and why.
    Stays(String),
}

/// One picture of a document, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureDone {
    /// Which object it is.
    pub object: u32,
    /// The first page it is drawn on, counted from 1.
    pub page: Option<usize>,
    /// How many columns it has.
    pub width: usize,
    /// How many rows.
    pub height: usize,
    /// How many dots an inch it has where it stands largest, on its poorer side.
    pub dots: Option<u32>,
    /// How many bytes it takes.
    pub bytes: usize,
    /// What became of it.
    pub made: Made,
}

impl PictureDone {
    /// What it takes afterwards.
    #[must_use]
    pub fn after(&self) -> usize {
        match self.made {
            Made::Smaller { bytes, .. } => bytes,
            Made::Fits | Made::Stays(_) => self.bytes,
        }
    }

    /// The same for the JSON report.
    pub(crate) fn to_json(&self) -> Value {
        let mut fields = vec![
            ("object".to_owned(), Value::Integer(i64::from(self.object))),
            ("page".to_owned(), Value::optional_count(self.page)),
            ("width".to_owned(), Value::count(self.width)),
            ("height".to_owned(), Value::count(self.height)),
            (
                "dots_per_inch".to_owned(),
                self.dots
                    .map_or(Value::Null, |dots| Value::Integer(i64::from(dots))),
            ),
            ("bytes_before".to_owned(), Value::count(self.bytes)),
            ("bytes_after".to_owned(), Value::count(self.after())),
        ];
        match &self.made {
            Made::Smaller {
                width,
                height,
                grey,
                jpeg,
                ..
            } => fields.extend([
                ("width_after".to_owned(), Value::count(*width)),
                ("height_after".to_owned(), Value::count(*height)),
                ("grey".to_owned(), Value::Bool(*grey)),
                ("jpeg".to_owned(), Value::Bool(*jpeg)),
            ]),
            Made::Fits => {}
            Made::Stays(why) => fields.push(("stays".to_owned(), Value::text(why))),
        }
        Value::Object(fields)
    }
}

/// The lines a person reads of what became of the pictures under `plan`: how many lost something
/// and what that saved, and how many stay for each reason.
#[must_use]
pub fn lines(done: &[PictureDone], plan: &PicturePlan) -> Vec<String> {
    let mut lines = Vec::new();
    let mut fewer = 0usize;
    let mut grey = 0usize;
    let mut jpeg = 0usize;
    let mut changed = Vec::new();
    for one in done {
        match &one.made {
            Made::Smaller {
                width,
                height,
                grey: is_grey,
                jpeg: is_jpeg,
                ..
            } => {
                let is_fewer = (*width, *height) != (one.width, one.height);
                fewer = fewer.saturating_add(usize::from(is_fewer));
                grey = grey.saturating_add(usize::from(*is_grey));
                jpeg = jpeg.saturating_add(usize::from(*is_jpeg));
                changed.push(one);
            }
            Made::Fits | Made::Stays(_) => {}
        }
    }
    let total = |of: &dyn Fn(&PictureDone) -> usize| {
        size(
            changed
                .iter()
                .map(|one| of(one))
                .fold(0, usize::saturating_add),
        )
    };
    if changed.is_empty() {
        lines.push(format!("none of {} was changed", done.len()));
    } else {
        let mut lost = Vec::new();
        if let (Some(FewerDots { dots, .. }), 1..) = (plan.fewer, fewer) {
            lost.push(format!("{fewer} have fewer dots, {dots} an inch"));
        }
        if grey > 0 {
            lost.push(format!("{grey} lost their colour"));
        }
        if jpeg > 0 {
            lost.push(format!(
                "{jpeg} are a JPEG of quality {}",
                plan.written_at()
            ));
        }
        lines.push(format!(
            "{} of {} written smaller, {} becomes {}: {}. What was taken out cannot be brought \
             back from this copy",
            changed.len(),
            done.len(),
            total(&|one| one.bytes),
            total(&PictureDone::after),
            lost.join(", ")
        ));
    }
    lines.extend(stays(done));
    lines
}

/// How many pictures stay for each reason, the commonest first.
pub(crate) fn stays(done: &[PictureDone]) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for one in done {
        if let Made::Stays(why) = &one.made {
            let count = counts.entry(why).or_default();
            *count = count.saturating_add(1);
        }
    }
    let mut counts: Vec<(&str, usize)> = counts.into_iter().collect();
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    counts
        .into_iter()
        .map(|(why, count)| match count {
            1 => format!("1 stays: {why}"),
            count => format!("{count} stay: {why}"),
        })
        .collect()
}

/// What a plan makes of a document's pictures.
#[derive(Debug, Default)]
pub(crate) struct Pictures {
    /// The pictures written anew, in the source's numbering.
    pub(crate) edits: Edits,
    /// Every picture, in the order of the objects.
    pub(crate) done: Vec<PictureDone>,
}

/// One picture of the document, and what is known of it before its samples are read.
struct Use {
    /// The object.
    id: ObjectId,
    /// The first page it is drawn on.
    page: Option<usize>,
    /// The widest and highest it stands, in inches, or why that is not known.
    stands: Result<[f64; 2], String>,
    /// Whether it says how much of another picture is seen.
    is_mask: bool,
    /// The mask its colours are mixed with (`/Matte`, §11.6.5.2), which has its grid and changes
    /// with it.
    mixed_with: Option<ObjectId>,
}

/// A document's pictures, with where each stands: read once, for as many plans as are tried.
pub(crate) struct Album<'a> {
    /// The document.
    document: &'a Document,
    /// Its pictures.
    uses: Vec<Use>,
    /// Why no picture may lose its colour, where the file is for a press.
    press: Option<String>,
    /// How hard to pack.
    level: u32,
    /// Whether the rewrite packs a JPEG once more where that is smaller.
    wraps: bool,
}

impl<'a> Album<'a> {
    /// Reads every page for where its pictures stand.
    pub(crate) fn of(document: &'a Document, streams: Streams) -> Self {
        Self {
            document,
            uses: uses(document),
            press: super::press(document),
            level: match streams {
                Streams::Recompress { level } => level,
                Streams::Carry => 9,
            },
            wraps: matches!(streams, Streams::Recompress { .. }),
        }
    }

    /// Whether the document holds no picture, so that no plan changes anything.
    pub(crate) const fn is_empty(&self) -> bool {
        self.uses.is_empty()
    }

    /// Makes the pictures by one plan.
    pub(crate) fn make(&self, plan: PicturePlan) -> Pictures {
        // not a repair: one plan gives one answer.
        let mut made = self.each(&[plan]).pop().unwrap_or_default();
        made.done.sort_by_key(|one| one.object);
        made
    }

    /// What each plan would make of the pictures: for each, every picture's account.
    pub(crate) fn weigh(&self, plans: &[PicturePlan]) -> Vec<Vec<PictureDone>> {
        self.each(plans)
            .into_iter()
            .map(|mut made| {
                made.done.sort_by_key(|one| one.object);
                made.done
            })
            .collect()
    }

    /// The pictures by each of several plans, the samples of each read once and only where a plan
    /// needs them.
    fn each(&self, plans: &[PicturePlan]) -> Vec<Pictures> {
        let mut all: Vec<Pictures> = plans.iter().map(|_| Pictures::default()).collect();
        for used in &self.uses {
            let object = self.document.get(used.id);
            let Some(stream) = object.as_stream() else {
                continue;
            };
            let mut shot = Shot::of(self.document, used, stream);
            let mixed = used.mixed_with.map(|id| (id, self.document.get(id)));
            let mut mask = mixed.as_ref().and_then(|(id, mask)| {
                let stream = mask.as_stream()?;
                Some((*id, stream, Reading::default()))
            });
            let (grid, dots) = (shot.grid, shot.dots.map(whole));
            for (plan, pictures) in plans.iter().zip(&mut all) {
                let kept = |stream: &Stream, id: ObjectId, made: Made| PictureDone {
                    object: id.number,
                    page: used.page,
                    width: grid[0],
                    height: grid[1],
                    dots,
                    bytes: stream.data.len(),
                    made,
                };
                let outcome = self.changed(used, &mut shot, *plan).and_then(|made| {
                    let Some(made) = made else {
                        return Ok(None);
                    };
                    let with = match &mut mask {
                        Some((_, mask, reading)) if made.grid != grid => {
                            Some(self.mask_on(mask, reading, made.grid)?)
                        }
                        _ => None,
                    };
                    let before = stream.data.len().saturating_add(
                        with.as_ref()
                            .and(mask.as_ref())
                            .map_or(0, |(_, mask, _)| mask.data.len()),
                    );
                    let after = made
                        .bytes()
                        .saturating_add(with.as_ref().map_or(0, Written::bytes));
                    if after >= before {
                        return Err("it would not become smaller".to_owned());
                    }
                    Ok(Some((made, with)))
                });
                let (made, with) = match outcome {
                    Ok(Some((made, with))) => {
                        let said = made.said();
                        pictures.edits.insert(used.id, made.object);
                        let with = with.map(|with| (with.said(), with.object));
                        (said, with)
                    }
                    Ok(None) => (Made::Fits, None),
                    Err(why) => (Made::Stays(why), None),
                };
                if let Some((id, stream, _)) = &mask {
                    // What keeps a picture keeps its mask, and is said once.
                    let (said, object) =
                        with.map_or((Made::Fits, None), |(said, object)| (said, Some(object)));
                    pictures.edits.extend(object.map(|object| (*id, object)));
                    pictures.done.push(kept(stream, *id, said));
                }
                pictures.done.push(kept(stream, used.id, made));
            }
        }
        all
    }

    /// The picture as `plan` has it, whether or not that is smaller; `None` where the plan asks
    /// nothing of it.
    ///
    /// # Errors
    ///
    /// Why it stays, as a person reads it.
    fn changed(
        &self,
        used: &Use,
        shot: &mut Shot<'_>,
        plan: PicturePlan,
    ) -> Result<Option<Written>, String> {
        let document = self.document;
        let stream = shot.stream;
        if let Some(why) = &shot.fixed {
            return Err(why.clone());
        }
        let grid = shot.grid;
        let space = document.get_key(&stream.dict, "ColorSpace");
        let has_colour = match space_of(document, &space) {
            Space::Colour(channels) | Space::Table { channels, .. } => channels > 1,
            // A JPEG 2000 picture may state its space in its own data: seen once it is read.
            Space::Ink | Space::Other => space.is_null(),
        };
        let asked_grey = plan.grey && has_colour && !used.is_mask;
        let in_colour = match &used.mixed_with {
            // The mask states the colour they are mixed with in the picture's own space.
            Some(_) => Some(MIXED),
            None => self.press.as_deref(),
        };
        let mut grey = asked_grey && in_colour.is_none();
        let smaller_grid = match (plan.fewer, &used.stands, shot.dots) {
            (Some(fewer), Ok(inches), Some(dots)) if dots > f64::from(fewer.above) => {
                Some(fewer_on(grid, *inches, fewer.dots))
            }
            _ => None,
        };
        // A stated quality is for pictures without loss, whatever their dots.
        let again = plan.quality.is_some()
            && !used.is_mask
            && codec(document, &stream.dict).is_none()
            && document.integer_key(&stream.dict, "BitsPerComponent") == Some(8)
            && matches!(space_of(document, &space), Space::Colour(1 | 3));
        if smaller_grid.is_none() && !grey && !again {
            return match (&used.stands, in_colour) {
                (Err(why), _) if plan.fewer.is_some() => Err(why.clone()),
                (_, Some(why)) if asked_grey => Err(why.to_owned()),
                _ => Ok(None),
            };
        }
        let (samples, own_space) = shot.reading.samples(document, stream)?;
        let mut entries = crossing(&stream.dict);
        if let Some(own) = own_space {
            entries.insert(Name::new(&b"ColorSpace"[..]), own.clone());
            entries.remove("Decode");
        }
        grey &= samples.channels > 1;
        if grey {
            entries.insert(Name::new(&b"ColorSpace"[..]), grey_space(document, &space));
            entries.remove("Decode");
        }
        let on = smaller_grid.unwrap_or(grid);
        // A picture that came as a photograph packs worse without loss than as it was.
        let how = How {
            grid: on,
            grey,
            quality: (!used.is_mask).then(|| plan.written_at()),
            without_loss: codec(document, &stream.dict).is_none(),
        };
        let known = shot.packed.iter().find(|(as_was, _)| *as_was == how);
        let packed = if let Some((_, packed)) = known {
            packed.clone()
        } else {
            let packed = self.shot_as(used, stream, samples, how)?;
            shot.packed.push((how, packed.clone()));
            packed
        };
        Ok(Some(packed.within(entries, on, grey)))
    }

    /// A picture's samples made what `how` says, and packed.
    fn shot_as(
        &self,
        used: &Use,
        stream: &Stream,
        samples: &Samples,
        how: How,
    ) -> Result<Packed, String> {
        let grey;
        let from = if how.grey {
            grey = in_grey(self.document, stream, samples)?;
            &grey
        } else {
            samples
        };
        let [width, height] = how.grid;
        if (width, height) == (from.width, from.height) {
            return self.packed(from, how);
        }
        // Colours mixed with their mask's are counted by it already: their plain mean, divided by
        // the mask's own, is the mean of the colours by how much of each is seen.
        let masked = match used.mixed_with {
            Some(_) => None,
            None => masked(self.document, &stream.dict)?,
        };
        let cover = masked.as_ref().map(|(grid, reversed)| Cover {
            grid,
            reversed: *reversed,
        });
        self.packed(&from.fewer(width, height, cover.as_ref()), how)
    }

    /// The mask a picture is mixed with, on the grid the picture has now.
    fn mask_on(
        &self,
        mask: &Stream,
        reading: &mut Reading,
        grid: [usize; 2],
    ) -> Result<Written, String> {
        let (samples, own_space) = reading.samples(self.document, mask)?;
        if own_space.is_some() || samples.channels != 1 {
            return Err(MIXED.to_owned());
        }
        let how = How {
            grid,
            grey: false,
            quality: None,
            without_loss: true,
        };
        let packed = self.packed(&samples.fewer(grid[0], grid[1], None), how)?;
        Ok(packed.within(crossing(&mask.dict), grid, false))
    }

    /// The samples written the smaller of the two ways they may be: as a JPEG, and without loss.
    fn packed(&self, samples: &Samples, how: How) -> Result<Packed, String> {
        let sides = (
            u32::try_from(samples.width).ok(),
            u32::try_from(samples.height).ok(),
        );
        let (Some(width), Some(height)) = sides else {
            return Err("it is too large".to_owned());
        };
        let coded = how.quality.and_then(|quality| {
            let components = match samples.channels {
                1 => DctComponents::Gray,
                3 => DctComponents::Rgb,
                // The encoder writes no JPEG of four inks.
                _ => return None,
            };
            Some(DctParameters {
                width,
                height,
                components,
                quality,
            })
        });
        let part = Part {
            left: 0,
            top: 0,
            width,
            height,
        };
        let packed = if how.without_loss || coded.is_none() {
            image(
                part,
                // The space is the picture's own entry, which the caller holds.
                (Object::Null, 8, samples.channels),
                &samples.data,
                self.level,
            )
        } else {
            None
        };
        let packed = packed.map(|(mut dict, data)| {
            dict.remove("ColorSpace");
            Packed {
                dict,
                data,
                jpeg: false,
            }
        });
        let Some(parameters) = coded else {
            return packed.ok_or_else(|| "it could not be packed".to_owned());
        };
        match (pdf_sandbox::encode_dct(&samples.data, parameters), packed) {
            (Ok(jpeg), Some(packed)) if packed.data.len() <= jpeg.len() => Ok(packed),
            (Ok(jpeg), _) => Ok(self.jpeg(samples, jpeg)),
            (Err(_), Some(packed)) => Ok(packed),
            (Err(error), None) => Err(error.to_string()),
        }
    }

    /// A JPEG with its entries, packed once more where that is smaller, as the rewrite does with
    /// every stream (ADR 0842): a second run over the file then finds nothing to do.
    fn jpeg(&self, samples: &Samples, jpeg: Vec<u8>) -> Packed {
        let mut dict = Dictionary::new();
        let mut set = |key: &'static [u8], value: Object| {
            dict.insert(Name::new(key), value);
        };
        let integer = |value: usize| Object::Integer(i64::try_from(value).unwrap_or(i64::MAX));
        let wrapped = self
            .wraps
            .then(|| flate_encode(&jpeg, self.level))
            .flatten()
            .filter(|wrapped| wrapped.len() < jpeg.len());
        let codec = name_of(b"DCTDecode");
        let (filter, data) = match wrapped {
            Some(wrapped) => (
                Object::Array(vec![name_of(b"FlateDecode"), codec].into()),
                wrapped,
            ),
            None => (codec, jpeg),
        };
        set(b"Width", integer(samples.width));
        set(b"Height", integer(samples.height));
        set(b"BitsPerComponent", Object::Integer(8));
        set(b"Filter", filter);
        set(b"Length", integer(data.len()));
        Packed {
            dict,
            data,
            jpeg: true,
        }
    }
}

/// How a picture is to be written: two plans that come to the same are packed once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct How {
    /// The grid.
    grid: [usize; 2],
    /// Whether without its colour.
    grey: bool,
    /// The JPEG quality; `None` for one that takes no loss but that of its dots.
    quality: Option<u8>,
    /// Whether packing without loss is tried.
    without_loss: bool,
}

/// Samples packed, with the entries that say how.
#[derive(Debug, Clone)]
struct Packed {
    /// The entries.
    dict: Dictionary,
    /// The data.
    data: Vec<u8>,
    /// Whether it is a JPEG.
    jpeg: bool,
}

impl Packed {
    /// The picture, with what else its dictionary says.
    fn within(self, mut entries: Dictionary, grid: [usize; 2], grey: bool) -> Written {
        for (key, value) in self.dict.iter() {
            entries.insert(key.clone(), value.clone());
        }
        Written {
            grid,
            grey,
            jpeg: self.jpeg,
            bytes: self.data.len(),
            object: Object::Stream(std::sync::Arc::new(Stream {
                dict: entries,
                data: self.data.into(),
                decryption_failed: false,
            })),
        }
    }
}

/// A picture written anew.
struct Written {
    /// Its grid.
    grid: [usize; 2],
    /// Whether it lost its colour.
    grey: bool,
    /// Whether it is a JPEG.
    jpeg: bool,
    /// How many bytes it takes.
    bytes: usize,
    /// The object.
    object: Object,
}

impl Written {
    /// How many bytes it takes.
    const fn bytes(&self) -> usize {
        self.bytes
    }

    /// What is said of it.
    const fn said(&self) -> Made {
        Made::Smaller {
            width: self.grid[0],
            height: self.grid[1],
            bytes: self.bytes,
            grey: self.grey,
            jpeg: self.jpeg,
        }
    }
}

/// One picture while the plans are gone through.
struct Shot<'a> {
    /// The picture.
    stream: &'a Stream,
    /// Its columns and rows.
    grid: [usize; 2],
    /// How many dots an inch it has where it stands largest, on its poorer side.
    dots: Option<f64>,
    /// What keeps it as it is under every plan.
    fixed: Option<String>,
    /// Its samples.
    reading: Reading,
    /// What it was packed as so far.
    packed: Vec<(How, Packed)>,
}

impl<'a> Shot<'a> {
    /// What is known before the samples are read.
    fn of(document: &Document, used: &Use, stream: &'a Stream) -> Self {
        // not a repair: a picture without a size is named with none, and stays.
        let grid = grid_of(document, &stream.dict).unwrap_or_default();
        let dots = used.stands.as_ref().ok().map(|inches| {
            let [across, down] = resolution(grid, *inches);
            across.min(down)
        });
        let fixed = if grid.contains(&0) {
            Some("it states no size".to_owned())
        } else {
            fixed(document, stream, used.mixed_with.is_some())
        };
        Self {
            stream,
            grid,
            dots,
            fixed,
            reading: Reading::default(),
            packed: Vec::new(),
        }
    }
}

/// A picture's columns and rows, where it states both.
fn grid_of(document: &Document, dict: &Dictionary) -> Option<[usize; 2]> {
    let side = |key: &str| {
        document
            .integer_key(dict, key)
            .and_then(|side| usize::try_from(side).ok())
            .filter(|side| *side > 0)
    };
    Some([side("Width")?, side("Height")?])
}

/// Why a picture mixed with its mask's colour stays, where its grid or its colours would change
/// without the mask.
const MIXED: &str = "its colours are mixed with its mask's, dot by dot";

/// A picture's samples, read when a plan first asks for them.
#[derive(Default)]
struct Reading {
    /// What reading them came to.
    read: Option<Result<(Samples, Option<Object>), String>>,
}

impl Reading {
    /// The samples, and the space they are in where the dictionary does not state it.
    fn samples(
        &mut self,
        document: &Document,
        stream: &Stream,
    ) -> Result<(&Samples, Option<&Object>), String> {
        match self.read.get_or_insert_with(|| read(document, stream)) {
            Ok((samples, space)) => Ok((samples, space.as_ref())),
            Err(why) => Err(why.clone()),
        }
    }
}

/// The entries that cross as the producer wrote them: all but how the samples are coded.
fn crossing(dict: &Dictionary) -> Dictionary {
    let mut entries = Dictionary::new();
    for (key, value) in dict.iter() {
        // `/DL` is how many bytes the filters give (Table 5), and those are other bytes now.
        if !matches!(
            key.as_bytes(),
            b"Filter" | b"DecodeParms" | b"Length" | b"DL" | b"SMaskInData"
        ) {
            entries.insert(key.clone(), value.clone());
        }
    }
    entries
}

/// How many dots an inch a grid has on each side.
#[expect(
    clippy::cast_precision_loss,
    reason = "a side is far under 2^52, where every whole number is an f64"
)]
fn resolution([width, height]: [usize; 2], [across, down]: [f64; 2]) -> [f64; 2] {
    let dots = |side: usize, inches: f64| {
        if inches > 0.0 {
            side as f64 / inches
        } else {
            f64::INFINITY
        }
    };
    [dots(width, across), dots(height, down)]
}

/// A resolution as a whole number, for a report.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to what a u32 holds"
)]
fn whole(dots: f64) -> u32 {
    dots.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// The grid with `dots` an inch, a part of a dot being a whole one, and no side larger than it was.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a side is at least one and at most what it was"
)]
fn fewer_on([width, height]: [usize; 2], [across, down]: [f64; 2], dots: u16) -> [usize; 2] {
    // A millionth of a dot is the matrix's own rounding and no dot.
    let side = |was: usize, inches: f64| {
        let wanted = (inches * f64::from(dots) - 1e-6).ceil().max(1.0);
        (wanted as usize).min(was)
    };
    [side(width, across), side(height, down)]
}

/// What about a picture keeps it as it is under every plan.
fn fixed(document: &Document, stream: &Stream, mixed_known: bool) -> Option<String> {
    let dict = &stream.dict;
    let entry = |key: &str| document.get_key(dict, key);
    let bits = document.integer_key(dict, "BitsPerComponent");
    let codec = codec(document, dict);
    let says = |why: &str| Some(why.to_owned());
    if entry("ImageMask") == Object::Boolean(true)
        || bits == Some(1)
        || matches!(
            codec.as_deref(),
            Some(b"CCITTFaxDecode" | b"CCF" | b"JBIG2Decode")
        )
    {
        return says("a dot of it is one bit, which has no shades to take a mean of");
    }
    // §8.9.6.4: "samples in the image that fall within this range" are masked, exactly.
    if entry("Mask").as_array().is_some() {
        return says("one of its colours is not drawn, and a mean would be another colour");
    }
    let mask = entry("SMask");
    let matte = |dict: &Dictionary| dict.get("Matte").is_some();
    let is_mixed = matte(dict) || mask.as_stream().is_some_and(|mask| matte(&mask.dict));
    if is_mixed && !mixed_known {
        return says(MIXED);
    }
    if document
        .integer_key(dict, "SMaskInData")
        .is_some_and(|stated| stated != 0)
    {
        return says("it carries what covers it inside its own data");
    }
    if dict.get("Alternates").is_some() {
        return says("others are stated to stand in for it");
    }
    match space_of(document, &entry("ColorSpace")) {
        Space::Ink => says("its colours are amounts of a named ink"),
        Space::Other if !entry("ColorSpace").is_null() => {
            says("its colour space is one this program takes no mean in")
        }
        Space::Table { .. } if !reads_its_table_plainly(document, dict, bits) => {
            says("its colour table is read by a rule of its own")
        }
        _ => None,
    }
}

/// Whether an `Indexed` picture's `/Decode` is absent or Table 88's default, `[0 2^n-1]`.
fn reads_its_table_plainly(document: &Document, dict: &Dictionary, bits: Option<i64>) -> bool {
    let stated = document.get_key(dict, "Decode");
    let Some(pair) = stated.as_array() else {
        return true;
    };
    let last = bits
        .and_then(|bits| u32::try_from(bits).ok())
        .filter(|bits| *bits <= 16)
        .map(|bits| f64::from((1u32 << bits).saturating_sub(1)));
    let pair: Vec<Option<f64>> = pair
        .iter()
        .map(|end| document.resolve(end).as_number())
        .collect();
    pair == [Some(0.0), last]
}

/// How much of each dot of a picture its mask shows (§8.9.6.3, §11.6.5.2), and whether 0 is what
/// is seen; `None` where it has no mask.
///
/// # Errors
///
/// Why the picture stays: its mask cannot be read, so nobody knows which dots are hidden.
fn masked(document: &Document, dict: &Dictionary) -> Result<Option<(Samples, bool)>, String> {
    let soft = document.get_key(dict, "SMask");
    // Table 87: a soft mask "shall override" the other two ways of masking.
    let (mask, stencil) = match soft.as_stream() {
        Some(mask) => (mask.clone(), false),
        None => match document.get_key(dict, "Mask").as_stream() {
            Some(mask) => (mask.clone(), true),
            None => return Ok(None),
        },
    };
    let falls = document
        .get_key(&mask.dict, "Decode")
        .as_array()
        .and_then(|pair| {
            let end = |at: usize| document.resolve(pair.get(at)?).as_number();
            Some(end(0)? > end(1)?)
        })
        .unwrap_or(false);
    let grid = mask_grid(document, &mask).ok_or("its mask cannot be read")?;
    // §8.9.6.2: a stencil's 0 is where the paint goes, under the default `/Decode`.
    Ok(Some((grid, falls != stencil)))
}

/// A mask's samples as shades from 0 to 255, whatever their depth.
fn mask_grid(document: &Document, mask: &Stream) -> Option<Samples> {
    let one_bit = document.get_key(&mask.dict, "ImageMask") == Object::Boolean(true)
        || document.integer_key(&mask.dict, "BitsPerComponent") == Some(1);
    if !one_bit {
        return read(document, mask)
            .ok()
            .map(|(samples, _)| samples)
            .filter(|samples| samples.channels == 1);
    }
    super::samples::read_bits(document, mask)
}

/// The picture's samples as this reader's grey of them, by §10.4.2.2.
///
/// > gray = 0 . 3 × red + 0 . 59 × green + 0 . 11 × blue
fn in_grey(document: &Document, stream: &Stream, samples: &Samples) -> Result<Samples, String> {
    let mut dict = stream.dict.clone();
    // Its masks stay beside it, and are not to be worked into the colours.
    dict.remove("SMask");
    dict.remove("Mask");
    let alone = Stream {
        dict,
        data: stream.data.clone(),
        decryption_failed: stream.decryption_failed,
    };
    let shown = pdf_model::image::decode(
        document,
        &alone,
        &Dictionary::new(),
        pdf_render::Color::BLACK,
        &pdf_model::colour::Conversion::device(),
    )
    .map_err(|error| error.to_string())?;
    let side = |side: u32| usize::try_from(side).unwrap_or(usize::MAX);
    let whole = shown.shortfall.is_none()
        && (side(shown.image.width), side(shown.image.height)) == (samples.width, samples.height);
    if !whole {
        return Err("its samples cannot be read whole".to_owned());
    }
    let data = shown
        .image
        .rgba_samples()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|[red, green, blue, _]| {
            let hundredths = u32::from(*red)
                .saturating_mul(30)
                .saturating_add(u32::from(*green).saturating_mul(59))
                .saturating_add(u32::from(*blue).saturating_mul(11));
            u8::try_from(hundredths.saturating_add(50) / 100).unwrap_or(u8::MAX)
        })
        .collect();
    Ok(Samples {
        channels: 1,
        data,
        ..*samples
    })
}

/// The space a picture that loses its colour is written in: `DeviceGray`, or `CalGray` where its
/// colours were stated without a device. A file for keeping may state no device's colours at all
/// (ISO 19005), and stays one.
fn grey_space(document: &Document, was: &Object) -> Object {
    let grey = Object::Name(Name::new(&b"DeviceGray"[..]));
    let mut family = document.resolve(was);
    // An `Indexed` space is as its base is.
    if let Some(parts) = family.as_array()
        && parts.first().map(|name| document.resolve(name)) == Some(name_of(b"Indexed"))
        && let Some(base) = parts.get(1)
    {
        family = document.resolve(base);
    }
    if family.as_array().is_none() {
        return grey;
    }
    // §8.6.5.2, with the white of the screen colours this reader's grey was taken from (D65) and
    // the exponent nearest their curve.
    let mut how = Dictionary::new();
    how.insert(
        Name::new(&b"WhitePoint"[..]),
        Object::Array(vec![Object::Real(0.9505), Object::Real(1.0), Object::Real(1.089)].into()),
    );
    how.insert(Name::new(&b"Gamma"[..]), Object::Real(2.2));
    Object::Array(vec![name_of(b"CalGray"), Object::Dictionary(how)].into())
}

/// A name.
fn name_of(name: &'static [u8]) -> Object {
    Object::Name(Name::new(name))
}

/// What names each picture: the streams whose resources do, and what else does.
#[derive(Default)]
struct Named {
    /// The pictures, in the order of the objects.
    pictures: BTreeSet<ObjectId>,
    /// For each, the pages, forms, patterns and glyphs whose resources name it.
    by_content: BTreeMap<ObjectId, BTreeSet<ObjectId>>,
    /// For each soft mask, the pictures it belongs to.
    masks: BTreeMap<ObjectId, BTreeSet<ObjectId>>,
    /// Pictures that something other than a drawing shows, with what.
    elsewhere: BTreeMap<ObjectId, &'static str>,
}

impl Named {
    /// Reads every object the document's trailer reaches.
    fn of(document: &Document) -> Self {
        let mut named = Self::default();
        let mut seen = BTreeSet::new();
        let mut waiting = Vec::new();
        for (_, value) in document.trailer().iter() {
            references(value, 0, &mut waiting);
        }
        while let Some(id) = waiting.pop() {
            let id = document.place_of(id).0;
            if !seen.insert(id) {
                continue;
            }
            let object = document.get(id);
            references(&object, 0, &mut waiting);
            match &object {
                Object::Stream(stream) => named.look(document, id, &stream.dict, true),
                Object::Dictionary(dict) => named.look(document, id, dict, false),
                _ => {}
            }
        }
        named
    }

    /// Notes what one object names.
    fn look(&mut self, document: &Document, id: ObjectId, dict: &Dictionary, is_stream: bool) {
        let place = |value: &Object| value.as_reference().map(|id| document.place_of(id).0);
        let is = |key: &str, name: &[u8]| {
            document.get_key(dict, key).as_name().map(Name::as_bytes) == Some(name)
        };
        if let Some(thumb) = dict.get("Thumb").and_then(place) {
            self.elsewhere
                .insert(thumb, "it is the small picture of a page");
        }
        if is_stream && is("Subtype", b"Image") {
            self.pictures.insert(id);
            if let Some(mask) = dict.get("SMask").and_then(place) {
                self.masks.entry(mask).or_default().insert(id);
            }
            let others = document.get_key(dict, "Alternates");
            for other in others.as_array().unwrap_or_default() {
                let other = document.resolve(other);
                if let Some(other) = other
                    .as_dict()
                    .and_then(|other| other.get("Image"))
                    .and_then(place)
                {
                    self.elsewhere
                        .insert(other, "it stands in for another picture");
                }
            }
            return;
        }
        let resources = document.get_key(dict, "Resources");
        let Some(resources) = resources.as_dict() else {
            return;
        };
        // §9.6.4: a Type 3 font's resources are those of its glyphs, each a stream of its own.
        let by: Vec<ObjectId> = if is("Type", b"Pages") {
            // What a node of the page tree hands down is named by pages, and all of them are read.
            Vec::new()
        } else if is("Subtype", b"Type3") {
            document
                .get_key(dict, "CharProcs")
                .as_dict()
                .map_or_default(|glyphs| {
                    glyphs
                        .iter()
                        .filter_map(|(_, glyph)| place(glyph))
                        .collect()
                })
        } else {
            vec![id]
        };
        for picture in pictures_in(document, resources) {
            self.by_content
                .entry(picture)
                .or_default()
                .extend(by.iter().copied());
        }
    }
}

impl Named {
    /// The pictures whose colours are mixed with their mask's, with that mask, where the two may
    /// change together: they have one grid, as Table 143 asks, and the mask serves nothing else.
    fn mixed(
        &self,
        document: &Document,
        is_drawn: impl Fn(&ObjectId) -> bool,
    ) -> BTreeMap<ObjectId, ObjectId> {
        self.masks
            .iter()
            .filter(|(mask, _)| {
                !is_drawn(mask)
                    && !self.by_content.contains_key(mask)
                    && !self.elsewhere.contains_key(mask)
            })
            .filter_map(|(mask, of)| {
                let [picture] = of.iter().copied().collect::<Vec<_>>().try_into().ok()?;
                let picture: ObjectId = picture;
                let dict = |id: ObjectId| {
                    document
                        .get(id)
                        .as_stream()
                        .map(|stream| stream.dict.clone())
                };
                let (of, by) = (dict(picture)?, dict(*mask)?);
                let is_whole = by.get("Matte").is_some()
                    && document.integer_key(&by, "BitsPerComponent") != Some(1)
                    && grid_of(document, &of)
                        .is_some_and(|grid| Some(grid) == grid_of(document, &by));
                is_whole.then_some((picture, *mask))
            })
            .collect()
    }
}

/// The external objects a resource dictionary names.
fn pictures_in(document: &Document, resources: &Dictionary) -> Vec<ObjectId> {
    document
        .get_key(resources, "XObject")
        .as_dict()
        .map_or_default(|named| {
            named
                .iter()
                .filter_map(|(_, value)| value.as_reference())
                .map(|id| document.place_of(id).0)
                .collect()
        })
}

/// Every reference in one value.
fn references(value: &Object, depth: usize, into: &mut Vec<ObjectId>) {
    if depth >= MAX_WALK_DEPTH {
        return;
    }
    let next = depth.saturating_add(1);
    match value {
        Object::Reference(id) => into.push(*id),
        Object::Array(items) => {
            for item in items.iter() {
                references(item, next, into);
            }
        }
        Object::Dictionary(dict) => {
            for (_, item) in dict.iter() {
                references(item, next, into);
            }
        }
        Object::Stream(stream) => {
            for (_, item) in stream.dict.iter() {
                references(item, next, into);
            }
        }
        _ => {}
    }
}

/// Every picture of the document, with how large it stands where it stands largest.
fn uses(document: &Document) -> Vec<Use> {
    let named = Named::of(document);
    if named.pictures.is_empty() {
        return Vec::new();
    }
    let mut largest: BTreeMap<ObjectId, ([f32; 2], usize)> = BTreeMap::new();
    let mut read: BTreeSet<ObjectId> = BTreeSet::new();
    let mut cut: BTreeSet<ObjectId> = BTreeSet::new();
    let fonts = FontCache::new();
    let pages = Pages::new(document);
    for (index, page) in pages.every().iter().enumerate() {
        let Some(page) = page else {
            continue;
        };
        let placed = place_pictures(document, page, &fonts);
        for (picture, [wide, high]) in placed.largest() {
            let ([widest, highest], _) = largest
                .entry(picture)
                .or_insert(([0.0; 2], index.saturating_add(1)));
            *widest = widest.max(wide);
            *highest = highest.max(high);
        }
        if placed.cut_short() {
            cut.extend(placed.read());
            cut.extend(pictures_in(document, &page.resources));
            cut.extend(placed.largest().map(|(picture, _)| picture));
        }
        read.extend(placed.read());
    }
    let stands = |picture: &ObjectId| -> Result<[f64; 2], String> {
        if let Some(why) = named.elsewhere.get(picture) {
            return Err((*why).to_owned());
        }
        let by = named.by_content.get(picture);
        let by = || by.into_iter().flatten();
        if cut.contains(picture) || by().any(|by| cut.contains(by)) {
            return Err(
                "a page it is on could not be read to its end, so it may stand larger there"
                    .to_owned(),
            );
        }
        let Some(([wide, high], _)) = largest.get(picture) else {
            return Err("no page draws it, so nobody knows how large it stands".to_owned());
        };
        if by().any(|by| !read.contains(by)) {
            return Err(
                "it is also in something no page draws, where nobody knows how large it stands"
                    .to_owned(),
            );
        }
        if *wide <= 0.0 || *high <= 0.0 {
            return Err("it stands on a line, with no area".to_owned());
        }
        // §8.3.2.3: a unit of default user space is a seventy-second of an inch.
        Ok([f64::from(*wide) / 72.0, f64::from(*high) / 72.0])
    };
    let mixed = named.mixed(document, |id| largest.contains_key(id));
    let with: BTreeSet<ObjectId> = mixed.values().copied().collect();
    named
        .pictures
        .iter()
        .filter(|id| !with.contains(id))
        .map(|id| {
            let of = named.masks.get(id);
            // A mask stands where its pictures do, and where it is drawn as a picture itself.
            let itself = largest.contains_key(id)
                || named.by_content.contains_key(id)
                || named.elsewhere.contains_key(id)
                || of.is_none();
            let places = of
                .into_iter()
                .flatten()
                .chain(itself.then_some(id))
                .map(&stands);
            let stands = places
                .reduce(|one, other| {
                    let ([wide, high], [wider, higher]) = (one?, other?);
                    Ok([wide.max(wider), high.max(higher)])
                })
                // not a repair: a picture without a mask is asked about itself, so there is one.
                .unwrap_or_else(|| Err("no page draws it".to_owned()));
            let page = std::iter::once(id)
                .chain(of.into_iter().flatten())
                .filter_map(|id| largest.get(id).map(|(_, page)| *page))
                .min();
            Use {
                id: *id,
                page,
                stands,
                is_mask: of.is_some(),
                mixed_with: mixed.get(id).copied(),
            }
        })
        .collect()
}

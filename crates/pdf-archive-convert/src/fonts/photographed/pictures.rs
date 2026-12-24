//! The pictures of the pages a conversion photographs: at which resolution, in how many parts, and
//! drawn once.
//!
//! # No count of pages, and no size of page, stops a picture
//!
//! A page is drawn and compressed one part at a time, so what is held raw is one part and never a
//! page or a document (ADR 9977). A part holds at most [`MOST_OF_A_PART`] pixels; a page past that
//! is drawn as several parts beside and above one another ([`parts`], ADR 9978). Only past what one
//! file is let hold — [`MOST_OF_A_DOCUMENT`] pixels, or [`MOST_BYTES`] once compressed — is the
//! resolution lowered, and then of the largest pages first ([`shares`], ADR 9979).
//!
//! # Where two parts meet
//!
//! ISO 32000-2 section 10.7.4 paints an image over a half-open region of device space, and in it
//! "only those pixels whose centres lie within the region shall be painted". Two parts sharing one edge therefore
//! paint every pixel once, whichever pixel the edge falls in, and section 8.9.5 gives neither part a
//! sample beyond its own. A reader that averages an image's edge over a pixel, as this one does
//! where it draws an image smaller than its samples, would let the paper through at such an edge.
//! So each part but the last of its row and column carries [`OVERLAP`] pixels of the next one, drawn
//! from the same marks, and the next one is painted over them: a choice of this converter's, which
//! no clause asks for or forbids.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use pdf_render::{Rasterizer as _, Size, TargetSpec, Transform};
use pdf_syntax::SharedBytes;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::flate_encode;
use rayon::prelude::*;
use render_cpu::CpuRasterizer;

use super::super::super::COMPRESSION_LEVEL;
use super::super::super::decision::Because;
use super::{DOTS_PER_INCH, PAGE_NOT_DRAWN, PICTURES_TOO_LARGE};

/// The most pixels one part of a page's picture holds: some thirty-three million, which is a page
/// of ISO 216's A3 at [`DOTS_PER_INCH`] with room to spare, 128 MiB while it is drawn.
const MOST_OF_A_PART: u64 = 1 << 25;

/// The side of the parts a larger page is divided into, in pixels, before [`OVERLAP`].
const PART_SIDE: u32 = 4096;

/// How many pixels of the next part each part repeats at its right and lower edges.
///
/// A reader drawing the picture at a tenth of its size or less averages some of them into one
/// device pixel, and the pixel an edge falls in is then painted whole by one part under the other.
const OVERLAP: u32 = 64;

/// The most pixels one page's picture is drawn to: the largest page ISO 19005-2 section 6.1.13
/// admits, 14 400 units a side, is 60 000 pixels a side at [`DOTS_PER_INCH`] and fits.
const MOST_OF_A_PAGE: u64 = 1 << 32;

/// The most pixels the pictures of one document are drawn to together: some two thousand Letter
/// pages at [`DOTS_PER_INCH`], and a bound on the time a document of enormous pages can ask for.
const MOST_OF_A_DOCUMENT: u64 = 1 << 34;

/// The most bytes the pictures of one document take together once compressed.
///
/// The output is held in memory while it is checked against its target, and a confined worker
/// answers with a copy of it inside an address space of 4 GiB, so a larger file could be written
/// by nobody.
const MOST_BYTES: u64 = 512 << 20;

/// How many times a document past [`MOST_BYTES`] is drawn again at a lower resolution. Each time
/// takes at least a tenth of the pixels away and as many as the bytes said were too many.
const MOST_REDRAWINGS: usize = 8;

/// The longest side drawn, in pixels: the bound up to which an `f32` holds a pixel's centre
/// ([`pdf_render::MAX_EXTENT`]'s own comment).
const LONGEST_SIDE: f64 = 8_388_608.0;

/// How large a document's pictures are let be.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    /// [`MOST_OF_A_DOCUMENT`].
    pixels: u64,
    /// [`MOST_BYTES`].
    bytes: u64,
}

/// The resolution one page's picture is drawn at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Resolution(f32);

impl Resolution {
    /// [`DOTS_PER_INCH`].
    pub(super) fn full() -> Self {
        Self(f32::from(DOTS_PER_INCH))
    }

    /// Device pixels to a unit of the display list's space, section 8.3.2.3's 72 to the inch.
    pub(super) fn scale(self) -> f32 {
        self.0 / 72.0
    }

    /// The whole dots to the inch, zero for a page so large that there is not one.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "at most DOTS_PER_INCH, and never negative"
    )]
    pub(super) fn dots_per_inch(self) -> u16 {
        self.0 as u16
    }

    /// The resolution at which `page` takes at most `pixels`, in whole dots to the inch where it
    /// comes to one or more.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "a resolution between nothing and DOTS_PER_INCH, whose rounding is downwards"
    )]
    fn within(page: Size, pixels: u64) -> Self {
        let full = Self::full();
        let longest = f64::from(page.width.max(page.height)) * f64::from(full.scale());
        let stated = pixels_at(page, full);
        if stated <= pixels && longest <= LONGEST_SIDE {
            return full;
        }
        let by_pixels = (pixels as f64 / stated as f64).sqrt();
        let share = by_pixels.min(LONGEST_SIDE / longest);
        let dots = f64::from(full.0) * share;
        Self(if dots >= 1.0 { dots.floor() } else { dots } as f32)
    }
}

/// The pixels a page takes at `resolution`, by the rounding its picture is drawn with.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a float cast saturates: NaN or a negative side is 0 and a huge one u64::MAX, which the bounds read"
)]
fn pixels_at(page: Size, resolution: Resolution) -> u64 {
    let side = |side: f32| pdf_render::whole_pixels(side.abs(), resolution.scale()) as u64;
    side(page.width).saturating_mul(side(page.height))
}

/// Whether pages of these sizes together are drawn at [`DOTS_PER_INCH`], as far as their pixels
/// decide it.
pub(super) fn all_at_full(pages: impl Iterator<Item = Size>) -> bool {
    let mut together = 0_u64;
    for page in pages {
        if Resolution::within(page, MOST_OF_A_PAGE) != Resolution::full() {
            return false;
        }
        together = together.saturating_add(pixels_at(page, Resolution::full()));
    }
    together <= MOST_OF_A_DOCUMENT
}

/// The resolution of each page, so that together they take at most `pixels`.
///
/// The largest pages are lowered first: every page is given the same number of pixels at most, the
/// largest number at which they fit together, so a page that asks for fewer keeps its sharpness
/// beside one that cannot.
fn shares(pages: &[Size], pixels: u64) -> Vec<Resolution> {
    let mut asked: Vec<u64> = pages
        .iter()
        .map(|&page| pixels_at(page, Resolution::full()).min(MOST_OF_A_PAGE))
        .collect();
    asked.sort_unstable();
    let mut left = pixels;
    let mut most = MOST_OF_A_PAGE;
    for (at, &page) in asked.iter().enumerate() {
        let rest = u64::try_from(asked.len().saturating_sub(at)).unwrap_or(u64::MAX);
        let share = left.checked_div(rest).unwrap_or(left);
        if page > share {
            most = share;
            break;
        }
        left = left.saturating_sub(page);
    }
    pages
        .iter()
        .map(|&page| Resolution::within(page, most))
        .collect()
}

/// One part of a page's picture.
#[derive(Debug, Clone)]
pub(super) struct Part {
    /// Its left and upper edge on the page's grid, in pixels.
    pub(super) at: (u32, u32),
    /// Its width and height.
    pub(super) size: (u32, u32),
    /// Its samples, three bytes each, deflated.
    data: SharedBytes,
}

impl Part {
    /// The image `XObject`: the samples in the sRGB `ICCBased` space at `space`.
    pub(super) fn image(&self, space: ObjectId) -> Object {
        let mut dict = Dictionary::new();
        let name = |word: &[u8]| Object::Name(Name::new(word));
        let length = i64::try_from(self.data.len()).unwrap_or(i64::MAX);
        for (key, value) in [
            ("Type", name(b"XObject")),
            ("Subtype", name(b"Image")),
            ("Width", Object::Integer(i64::from(self.size.0))),
            ("Height", Object::Integer(i64::from(self.size.1))),
            (
                "ColorSpace",
                Object::Array(vec![name(b"ICCBased"), Object::Reference(space)].into()),
            ),
            ("BitsPerComponent", Object::Integer(8)),
            ("Filter", name(b"FlateDecode")),
            ("Length", Object::Integer(length)),
        ] {
            dict.insert(Name::new(key.as_bytes()), value);
        }
        Object::Stream(std::sync::Arc::new(Stream {
            dict,
            data: self.data.clone(),
            decryption_failed: false,
        }))
    }
}

/// The picture of one page.
#[derive(Debug, Clone)]
pub(super) struct Picture {
    /// What it was drawn at.
    pub(super) resolution: Resolution,
    /// The width of the whole page on its grid, in pixels.
    pub(super) width: u32,
    /// Its height.
    pub(super) height: u32,
    /// The parts, in the order they are painted. A part of nothing but paper is left out where the
    /// page has others.
    pub(super) parts: Vec<Part>,
    /// The bytes of the parts together.
    bytes: u64,
}

/// The parts a grid of `width` by `height` is drawn in: one, or squares of `side` that each repeat
/// `overlap` pixels of the next.
fn parts(
    (width, height): (u32, u32),
    most: u64,
    side: u32,
    overlap: u32,
) -> Vec<((u32, u32), (u32, u32))> {
    if u64::from(width).saturating_mul(u64::from(height)) <= most {
        return vec![((0, 0), (width, height))];
    }
    let starts = |extent: u32| (0..extent).step_by(usize::try_from(side).unwrap_or(usize::MAX));
    let reach = side.saturating_add(overlap);
    starts(height)
        .flat_map(|down| starts(width).map(move |across| (across, down)))
        .map(|(across, down)| {
            (
                (across, down),
                (
                    width.saturating_sub(across).min(reach),
                    height.saturating_sub(down).min(reach),
                ),
            )
        })
        .collect()
}

/// `list` drawn by the oracle backend at `resolution`, one part after another.
fn drawn(
    list: &pdf_render::DisplayList,
    resolution: Resolution,
    divided: impl Fn((u32, u32)) -> Vec<((u32, u32), (u32, u32))>,
) -> Result<Picture, Because> {
    let not_drawn = || Because::NotBuiltYet(PAGE_NOT_DRAWN);
    let whole =
        TargetSpec::for_page(list, resolution.scale(), u64::MAX).map_err(|_| not_drawn())?;
    let divided = divided((whole.width, whole.height));
    let alone = divided.len() == 1;
    let mut picture = Picture {
        resolution,
        width: whole.width,
        height: whole.height,
        parts: Vec::new(),
        bytes: 0,
    };
    // Several at a time, because a part is worked on by one thread from its first pixel to its last
    // deflated byte: the largest page a file may state, 225 parts, takes 17 s where one after
    // another took 45 on the same busy machine. Not all at once, because a part being drawn holds
    // a hundred and twenty megabytes.
    for divided in divided.chunks(AT_ONCE) {
        let drawn: Vec<Result<Option<Part>, Because>> = divided
            .par_iter()
            .map(|&(at, size)| one_part(list, whole.transform, (at, size), alone))
            .collect();
        for part in drawn {
            let Some(part) = part? else { continue };
            picture.bytes = picture
                .bytes
                .saturating_add(u64::try_from(part.data.len()).unwrap_or(u64::MAX));
            picture.parts.push(part);
        }
    }
    Ok(picture)
}

/// How many parts of one page are drawn at a time.
const AT_ONCE: usize = 4;

/// The part of `list` under `page` whose first pixel is `at` and which is `size` pixels: `None`
/// where it is one of several and holds nothing but paper, which is what a page shows where nothing
/// is painted.
fn one_part(
    list: &pdf_render::DisplayList,
    page: Transform,
    (at, (width, height)): ((u32, u32), (u32, u32)),
    alone: bool,
) -> Result<Option<Part>, Because> {
    let not_drawn = || Because::NotBuiltYet(PAGE_NOT_DRAWN);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a side is at most LONGEST_SIDE, inside f32's exact integers"
    )]
    let moved = Transform::new(1.0, 0.0, 0.0, 1.0, -(at.0 as f32), -(at.1 as f32));
    let raster = CpuRasterizer::new()
        .rasterize(
            list,
            TargetSpec {
                width,
                height,
                transform: page.then(moved),
            },
        )
        .map_err(|_| not_drawn())?;
    if !alone && raster.data.iter().all(|sample| *sample == u8::MAX) {
        return Ok(None);
    }
    // The alpha is dropped because every sample's is 255: section 11.4.7 composited the page
    // onto white before the raster left the backend (`pdf_transform::render::encode` relies on
    // the same fact).
    let samples: Vec<u8> = raster
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    drop(raster);
    // The converter's level for whatever it writes: over a page of text 9 takes six times as long as
    // 6 (2.3 s and 0.4) and leaves a sixth of the bytes away, of a file that is kept.
    let mut data = flate_encode(&samples, COMPRESSION_LEVEL).ok_or_else(not_drawn)?;
    // The encoder reserves half of what it is given, which a page of text takes a twentieth of. Kept
    // for a page three hundred times over, what is reserved and never written is the whole address
    // space of a confined worker.
    data.shrink_to_fit();
    Ok(Some(Part {
        at,
        size: (width, height),
        data: data.into(),
    }))
}

/// A page's picture is of its content and of the annotations it is drawn with.
type Key = (usize, BTreeSet<ObjectId>);

/// The pictures drawn so far for one document, each kept until the page is asked for at another
/// resolution.
///
/// A document is decided many times over before it is written, each time with the pages its answers
/// then photograph, and what a page looks like is the same every time. Drawing is the dear part,
/// so it is done once (ADR 9977).
#[derive(Debug, Default)]
pub(in super::super::super) struct Pictures {
    /// Each picture, by its page.
    held: RefCell<BTreeMap<Key, Picture>>,
}

/// The most pixels of pages that wait to be drawn together: eight Letter pages.
const MOST_WAITING: u64 = 1 << 26;

/// Pages read and not yet drawn, because they are drawn beside one another.
#[derive(Debug, Default)]
pub(super) struct Waiting {
    /// Each page and its marks.
    pages: Vec<(Key, pdf_render::DisplayList)>,
    /// The pixels they take.
    pixels: u64,
}

impl Waiting {
    /// Adds a page, and says whether they are to be drawn before another is read.
    pub(super) fn with(&mut self, key: Key, list: pdf_render::DisplayList) -> bool {
        let pixels = pixels_at(list.page_size, Resolution::full());
        self.pixels = self.pixels.saturating_add(pixels);
        self.pages.push((key, list));
        self.pixels >= MOST_WAITING
    }
}

/// One page to be drawn: which, how large, and the marks.
pub(super) struct Asked<'a> {
    /// The page (zero-based) and the annotations it is drawn with.
    pub(super) key: Key,
    /// Its size in the display list's units.
    pub(super) size: Size,
    /// Interprets the page again, for its marks.
    pub(super) list: Box<dyn Fn() -> pdf_render::DisplayList + 'a>,
}

impl Pictures {
    /// Whether the page `key` is held at [`DOTS_PER_INCH`].
    pub(super) fn holds_at_full(&self, key: &Key) -> bool {
        self.held
            .borrow()
            .get(key)
            .is_some_and(|picture| picture.resolution == Resolution::full())
    }

    /// The pages of `waiting` drawn at [`DOTS_PER_INCH`], where [`all_at_full`] said they are, and
    /// none left waiting.
    ///
    /// Beside one another, because a page of text is one part, which one thread draws and deflates:
    /// one after another, three hundred pages took a second and more each.
    pub(super) fn at_full(&self, waiting: &mut Waiting) -> Result<(), Because> {
        let drawn: Vec<(Key, Result<Picture, Because>)> = std::mem::take(&mut waiting.pages)
            .into_par_iter()
            .map(|(key, list)| (key, drawn_whole(&list, Resolution::full())))
            .collect();
        waiting.pixels = 0;
        for (key, picture) in drawn {
            self.keep(&key, picture?);
        }
        Ok(())
    }

    /// The held picture of `key` at `resolution`, or the one `draw` makes.
    fn one(
        &self,
        key: &Key,
        resolution: Resolution,
        draw: impl FnOnce() -> Result<Picture, Because>,
    ) -> Result<Picture, Because> {
        if let Some(picture) = self
            .held
            .borrow()
            .get(key)
            .filter(|picture| picture.resolution == resolution)
        {
            return Ok(picture.clone());
        }
        let picture = draw()?;
        self.keep(key, picture.clone());
        Ok(picture)
    }

    /// Holds `picture`, giving up the others where they would take more than one document's
    /// pictures may: a page drawn with an annotation and without it is two pictures here.
    fn keep(&self, key: &Key, picture: Picture) {
        let mut held = self.held.borrow_mut();
        held.remove(key);
        let together = held
            .values()
            .map(|one| one.bytes)
            .fold(picture.bytes, u64::saturating_add);
        if together > MOST_BYTES {
            held.clear();
        }
        held.insert(key.clone(), picture);
    }

    /// The picture of each page, at the resolutions at which they make one file.
    pub(super) fn of(&self, pages: &[Asked<'_>]) -> Result<Vec<Picture>, Because> {
        self.within(
            pages,
            Bounds {
                pixels: MOST_OF_A_DOCUMENT,
                bytes: MOST_BYTES,
            },
        )
    }

    /// [`Self::of`], under `bounds`.
    fn within(&self, pages: &[Asked<'_>], bounds: Bounds) -> Result<Vec<Picture>, Because> {
        let sizes: Vec<Size> = pages.iter().map(|page| page.size).collect();
        let mut pixels = bounds.pixels;
        for _ in 0..=MOST_REDRAWINGS {
            let mut pictures = Vec::new();
            let (mut bytes, mut painted) = (0_u64, 0_u64);
            for (page, resolution) in pages.iter().zip(shares(&sizes, pixels)) {
                let picture = self.one(&page.key, resolution, || {
                    drawn_whole(&(page.list)(), resolution)
                })?;
                bytes = bytes.saturating_add(picture.bytes);
                painted = painted.saturating_add(pixels_at(page.size, resolution));
                if bytes <= bounds.bytes {
                    pictures.push(picture);
                } else {
                    // The rest are drawn for their number of bytes alone.
                    pictures.clear();
                }
            }
            if bytes <= bounds.bytes {
                return Ok(pictures);
            }
            pixels = fewer(pixels.min(painted), bytes, bounds.bytes);
        }
        Err(Because::NotBuiltYet(PICTURES_TOO_LARGE))
    }
}

/// `list` drawn whole at `resolution`, in as many parts as that takes.
fn drawn_whole(list: &pdf_render::DisplayList, resolution: Resolution) -> Result<Picture, Because> {
    drawn(list, resolution, |grid| {
        parts(grid, MOST_OF_A_PART, PART_SIDE, OVERLAP)
    })
}

/// The pixels to draw in place of `pixels`, which came to `bytes` where `most` are let: as many
/// fewer as the bytes were too many, and a tenth again, because a smaller drawing of the same marks
/// takes more bytes to the pixel.
fn fewer(pixels: u64, bytes: u64, most: u64) -> u64 {
    let share = u128::from(pixels)
        .saturating_mul(u128::from(most))
        .checked_div(u128::from(bytes))
        .unwrap_or(0);
    u64::try_from(share.saturating_mul(9) / 10).unwrap_or(pixels)
}

#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;

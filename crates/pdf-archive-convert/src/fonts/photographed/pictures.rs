//! The pictures of the pages a conversion photographs: at which resolution and in how many parts.
//! Which of them are kept, and how each is drawn once, is [`super::kept`]'s.
//!
//! # No count of pages, and no size of page, stops a picture
//!
//! A page is drawn and compressed one part at a time, so what is held raw is one part and never a
//! page or a document (ADR 9977). A part holds at most [`MOST_OF_A_PART`] pixels; a page past that
//! is drawn as several parts beside and above one another ([`parts`], ADR 9978). Only past what one
//! file is let hold — [`MOST_OF_A_DOCUMENT`] pixels, or [`MOST_BYTES`] once compressed — is the
//! resolution lowered, and then of the largest pages first ([`most_each`], ADR 9979).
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

use pdf_render::{Rasterizer as _, Size, TargetSpec, Transform};
use pdf_syntax::SharedBytes;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::flate_encode;
use rayon::prelude::*;
use render_cpu::CpuRasterizer;

use super::super::super::COMPRESSION_LEVEL;
use super::super::super::decision::Because;
use super::{DOTS_PER_INCH, PAGE_NOT_DRAWN};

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
pub(super) const MOST_OF_A_DOCUMENT: u64 = 1 << 34;

/// The most bytes the pictures of one document take together once compressed.
///
/// The output is held in memory while it is checked against its target, and a confined worker
/// answers with a copy of it inside an address space of 4 GiB, so a larger file could be written
/// by nobody.
pub(super) const MOST_BYTES: u64 = 512 << 20;

/// The longest side drawn, in pixels: the bound up to which an `f32` holds a pixel's centre
/// ([`pdf_render::MAX_EXTENT`]'s own comment).
const LONGEST_SIDE: f64 = 8_388_608.0;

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

    /// The resolution as something pictures are kept by: equal for the same resolution and no other.
    pub(super) fn exactly(self) -> u32 {
        self.0.to_bits()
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
    pub(super) fn within(page: Size, pixels: u64) -> Self {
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
pub(super) fn pixels_at(page: Size, resolution: Resolution) -> u64 {
    let side = |side: f32| pdf_render::whole_pixels(side.abs(), resolution.scale()) as u64;
    side(page.width).saturating_mul(side(page.height))
}

/// Whether pages of these sizes together are drawn at [`DOTS_PER_INCH`] in at most `pixels`.
pub(super) fn all_at_full(pages: impl Iterator<Item = Size>, pixels: u64) -> bool {
    let mut together = 0_u64;
    for page in pages {
        if Resolution::within(page, MOST_OF_A_PAGE) != Resolution::full() {
            return false;
        }
        together = together.saturating_add(pixels_at(page, Resolution::full()));
    }
    together <= pixels
}

/// The most pixels each page is given, so that together they take at most `pixels`.
///
/// The largest pages are lowered first: every page is given the same number of pixels at most, the
/// largest number at which they fit together, so a page that asks for fewer keeps its sharpness
/// beside one that cannot.
pub(super) fn most_each(pages: &[Size], pixels: u64) -> u64 {
    let mut asked: Vec<u64> = pages
        .iter()
        .map(|&page| pixels_at(page, Resolution::full()).min(MOST_OF_A_PAGE))
        .collect();
    asked.sort_unstable();
    let mut left = pixels;
    for (at, &page) in asked.iter().enumerate() {
        let rest = u64::try_from(asked.len().saturating_sub(at)).unwrap_or(u64::MAX);
        let share = left.checked_div(rest).unwrap_or(left);
        if page > share {
            return share;
        }
        left = left.saturating_sub(page);
    }
    MOST_OF_A_PAGE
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
    pub(super) bytes: u64,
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

/// `list` drawn whole at `resolution`, in as many parts as that takes.
pub(super) fn drawn_whole(
    list: &pdf_render::DisplayList,
    resolution: Resolution,
) -> Result<Picture, Because> {
    drawn(list, resolution, |grid| {
        parts(grid, MOST_OF_A_PART, PART_SIDE, OVERLAP)
    })
}

#[cfg(test)]
#[path = "pictures_tests.rs"]
pub(super) mod tests;

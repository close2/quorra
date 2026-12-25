//! The print display list written as an XPS package (ECMA-388, first edition), by RFC 0017 §3.5's
//! table.
//!
//! # The shape of a page
//!
//! A `FixedPage` holds one root `<Canvas>` whose `RenderTransform` takes the list's space — ISO
//! 32000-2's default user space, points with y up — to section 10.3's page units, 1/96 inch with y
//! down, and whose `Clip` is the list's content clip (§14.11.2.1). Every command is then written
//! in the list's own coordinates under that one transform, so a number in the markup is the list's
//! number, unconverted. Inside it:
//!
//! - a **clip** is a `<Canvas>` whose `Clip` is a `PathGeometry` carrying the clip's own transform
//!   and fill rule (sections 11.2.1, 14.3), one canvas per link of the list's clip chain — a run of
//!   rectangles each inside the last being one canvas, its innermost (ADR 4472) — held open across
//!   consecutive commands that share the chain (ADR 4423 point 4);
//! - a **group** — isolated, non-knockout, `Normal` — is a `<Canvas>` with an `Opacity`, written
//!   even where it is 1 so that the reader knows the canvas for a group (ADR 4425 point 1): section
//!   18.5 composes such a canvas on a transparent temporary surface, which is §11.4's isolated group,
//!   and a non-isolated one's result too where all its elements are `Normal` (ADR 4895).
//!   A group whose alpha is shape is written without its own clip where its elements are all
//!   painted inside it (`classify::blit_clip`, ADR 4469);
//! - an **alpha soft mask** is the `OpacityMask` of a canvas around the masked command, a
//!   `VisualBrush` whose visual is the mask's commands at the page's own scale (sections 13.4, 13.8);
//!   a **luminosity mask, or a mask with a transfer function**, which section 13.8's alpha cannot
//!   state, is an `ImageBrush` of the oracle's mask values at the job's pixels (ADR 4927);
//! - a **fill** or **stroke** is a `<Path>` whose `RenderTransform` is the command's transform, its
//!   colour an opaque `#FFRRGGBB` and its alpha the path's `Opacity` (sections 11.1, 14.1, 15.2);
//!   the thinnest line's pen is one job pixel thick (ADR 4893), and a stroke whose mitres the
//!   limit keeps at some joins and bevels at others is its outline, filled (ADR 4894);
//! - an **image** is a `<Path>` over the unit square with an `ImageBrush` of a PNG part — or, in a
//!   job whose [`Options::jpeg_passthrough`] asks for it, of the document's own JPEG where
//!   [`super::passthrough`] finds it qualifies (section 9.1.5.1, ADR 4493) — (sections
//!   9.1.5.2, 13.3), flipped so that the first row of samples is at the top, as §8.9.4 places it:
//!   the oracle's reduction of its samples where they are finer than the job (ADR 4471), and, where
//!   the oracle draws it by §10.7.4's pixel centres, the pixels it draws at whole job pixels under
//!   the image's square as a clip (ADR 4470).
//!
//! A glyph the interpretation's side table names ([`PageToWrite::glyphs`]) is a glyph of a
//! `<Glyphs>` run over a font rebuilt from the list's outlines, so that the page keeps its text
//! ([`super::runs`], ADRs 4422 and 4477 to 4480). Any other path drawn more than once — a glyph the
//! table does not name, a repeated mark — is one `PathGeometry` in the page's resource dictionary,
//! referenced per use (section 14.2), within section 18.2's 10 000 resources.
//!
//! # Fallbacks
//!
//! A top-level command any part of which [`Construct`] names is the oracle's raster of every command
//! up to and including it, over its bounding box at the job's resolution, placed opaque where it
//! stood, with the commands after it written over it (ADR 4427 point 1's *region*). Consecutive such
//! commands share one region. A page whose regions cover more than half of it, or whose list carries
//! a state the oracle applies to everything (`classify::page_state`), is one raster of the page.
//! Each is a [`Fallback`] in the answer, so the job's report names it (ADR 4427 point 2).

use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::hash::{Hash as _, Hasher as _};
use std::num::NonZeroU64;
use std::sync::Arc;

use pdf_render::{
    ClipId, Command, DisplayList, FillRule, Image, ImageSource, LineCap, LineJoin, Paint, Path,
    PathCommand, Point, Raster, Rasterizer as _, Rect, SampleLayout, SoftMaskId, Stroke,
    TargetSpec, Transform,
};

use super::classify::{self, Construct, Link, Mitre};
use super::figures;
use super::markup::{MOST_ELEMENTS, colour, fill_rule_name, matrix, path_data};
use super::names;
use super::native::{self, ColourAsSrgb, ColoursSent, PageColours, ProfileParts};
use super::near::Near;
use super::passthrough::{ImageAsPng, ImagesPassed, Passed, Verdicts};
use super::runs::{self, GlyphAsPath, GlyphUse, GlyphsAsPaths, PageGlyphs, Run, RunFill};
use super::tiles::{self, Kept, TiledRegion};
use super::zip::{self, Entry, ZipError};
use crate::ticket::Ticket;
use pdf_render::TiledPart;

/// One page of a job: its print display list and the raster the job would draw it onto.
#[derive(Debug, Clone, Copy)]
pub struct PageToWrite<'a> {
    /// The page's marks under the print intent (ADR 4339 point 1).
    pub list: &'a DisplayList,
    /// The job's resolution, at which fallbacks are drawn and against which a stroke's thinness
    /// and an image's magnification are judged.
    pub target: TargetSpec,
    /// Which of the list's fills are glyphs, of which font and character (ADR 4422 point 2): the
    /// fills it names are written as glyph runs over fonts rebuilt from their outlines, so that
    /// the page keeps its text. A mark that carries its tiling (`GlyphMark::tiling`) is written as
    /// its outline under the tiling's brush beside a run of its text (ADR 4981). Empty for a list
    /// whose glyphs are to stay paths.
    pub glyphs: &'a [pdf_render::GlyphMark],
    /// Which of the list's paths, not glyphs, were filled with a tiling pattern, and what each
    /// tiling expanded (ADR 5031): each is written as the path filled with the tiling's brush where
    /// what it records is what the list holds, as a tiled glyph's outline is. Empty for a list
    /// whose tilings are to stay tiles.
    pub tiled_fills: &'a [pdf_render::TiledFill],
    /// Which of the list's images were decoded from a `DCTDecode` codestream, and that codestream
    /// (ADR 4493): read only where [`Options::jpeg_passthrough`] asks. Empty for a list whose
    /// images are all to be PNG.
    pub images: &'a [pdf_render::ImageMark],
    /// Which of the list's solid fills and strokes are an `ICCBased` colour, with its components
    /// and profile (ADRs 4618 and 4619): read only where [`Options::native_colour`] asks. Empty for
    /// a list whose colours are all to be sRGB.
    pub colours: &'a [pdf_render::ColourMark],
}

/// What a job asks of the writer beyond its pages and its ticket.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one option's yes or no, set by a person and off by default"
)]
pub struct Options {
    /// Write an image decoded from a `DCTDecode` codestream as that codestream, where it qualifies
    /// and `pdf-sandbox` has decoded it once to exactly the oracle's samples
    /// ([`super::passthrough`]); every other image stays PNG. Off by default: the owner's `A1835`
    /// keeps a document's bytes away from the consumer's JPEG decoder unless a person asks.
    pub jpeg_passthrough: bool,
    /// Write a solid colour the side table names as its own components under the document's own
    /// profile, section 15.2's `ContextColor`, where [`super::native`] finds it qualifies; every
    /// other colour stays the oracle's sRGB. Off by default: the owner's `A1835` keeps sRGB, which
    /// is what the screen showed, unless a person asks.
    pub native_colour: bool,
    /// Under [`Self::native_colour`], fill a glyph of a `<Glyphs>` run in section 15.2's
    /// `ContextColor` as a `<Path>` is filled, rather than in the oracle's sRGB (ADR 4725 point 1).
    /// Off by default, and no command line sets it: it exists for the probe that prints such a run
    /// to read back where its colour is lost (`print-windows`' `glyph_run_probe` example, ADR
    /// 4745), and for a consumer a printed PDF shows prints one.
    pub context_colour_in_runs: bool,
    /// Write a glyph filled with a tiling pattern as a `<Glyphs>` run of its own whose `Fill` is
    /// the tiling's `VisualBrush` (ECMA-388 sections 12.1 and 13.4), with no `<Path>` of its
    /// outline and no trace run beside it (ADR 5030). Off by default, and no command line sets it:
    /// it exists for the probe that prints such a run to read back whether a consumer paints a
    /// run's brush (`print-windows`' `tiled_run_probe` example), so that whether ADR 4898's trace
    /// can be dropped for tiled glyphs is decided on what a printed PDF shows.
    pub tiled_brush_in_runs: bool,
    /// Write a path, not a glyph, filled or stroked with a tiling pattern as its outline under the
    /// tiling's tiled `VisualBrush` (ADRs 5031, 5045 and 5095) rather than as the oracle's tiles.
    /// Off by default, and no command line sets it; `print-windows`' `tiled_path_probe` example
    /// asks for it (ADR 5093). Microsoft Print to PDF prints the brush where the package places it
    /// — the lattice of CI's `tiling-fill` ring held to a third of a point — but as one image of
    /// the region at the queue's resolution where the tiles print as vectors, and check 3's
    /// 72-dpi reading of that image scores 0.865 where the tiles score 0.99996, so the route stays
    /// asked for until that reading and the owner's word on a driver's raster settle it. A
    /// glyph's tiled fill keeps its brush.
    pub tiled_paths_as_brushes: bool,
    /// Write every page as one raster of the oracle's drawing of it, [`Construct::Asked`]: RFC
    /// 0017 section 4.2's `--raster`, which only a person's request turns on (ADR 4975). Off by
    /// default: the owner's `A1762` prefers XPS's own constructs, a raster being "only a fallback,
    /// or if the user explicitly asked for rasterizing".
    pub raster: bool,
    /// The most pixels one raster of a fallback region may hold, past which the region is drawn
    /// as horizontal bands of its full width, each as many whole rows as the budget holds (RFC
    /// 0017 section 3.8's bands, ADR 4999). `None` draws each region as one raster.
    ///
    /// A caller passes the budget that refuses a page's whole raster — `print-windows` passes
    /// `viewer_core::MAX_PIXELS`, the bound every frame is drawn under — so that a page past it
    /// still prints, the oracle drawing it a band at a time. Each band is a window of the page's
    /// own device grid (`render_cpu::CpuRasterizer::rasterize_window`), placed on whole pixels
    /// where the band above it ends, so the joins are the page's own pixels and no seam.
    pub band_pixels: Option<NonZeroU64>,
}

/// What [`PageWriter::paint_text`] decided of a colour, for the report: the profile part it went
/// under, why it stayed sRGB, or `None` where nothing marked it.
type Decided = Option<Result<usize, ColourAsSrgb>>;

/// A region the oracle drew because XPS markup could not state it (ADR 4427).
#[derive(Debug, Clone, PartialEq)]
pub struct Fallback {
    /// Which page of the job, zero-based.
    pub page: usize,
    /// The region in the page's default user space, in points.
    pub rect: Rect,
    /// The first construct inside it that forced it, by RFC 0017 §3.5's row.
    pub construct: Construct,
    /// Whether this is the whole page as one raster.
    pub whole_page: bool,
    /// Its size at the job's resolution, in pixels.
    pub pixels: u64,
    /// The bytes its PNG parts cost.
    pub bytes: usize,
    /// How many rasters it was drawn as: one, or the bands a region past
    /// [`Options::band_pixels`] is cut into (ADR 4999).
    pub bands: u32,
    /// How many commands the oracle was given to draw it: those that can mark it, or near it, up
    /// to the last one it shows (ADR 10212).
    pub commands: usize,
}

/// A written package and what of it is the oracle's raster.
#[derive(Debug, Clone)]
pub struct Written {
    /// The package: an OPC ZIP archive of XPS parts.
    pub package: Vec<u8>,
    /// Every fallback in it, in page order.
    pub fallbacks: Vec<Fallback>,
    /// How many glyphs went into runs, and which stayed paths, by reason (ADR 4480).
    pub glyphs: GlyphsAsPaths,
    /// Where the job asked for JPEGs passed through, how many were and why the rest were not
    /// (ADR 4493); empty where it did not ask.
    pub images: ImagesPassed,
    /// How many times a list's own image samples were encoded as PNG: once for each distinct
    /// image, however many times the pages paint it (ADR 4571).
    pub samples_encoded: usize,
    /// Where the job asked for native colour, how many colours went under their own profile and
    /// why the marked rest did not (ADR 4618 point 5); empty where it did not ask.
    pub colours: ColoursSent,
}

/// Why a package could not be written.
#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    /// A job of no pages has nothing to print (ECMA-388 section 10.2: a fixed document holds at
    /// least one page).
    #[error("a job of no pages")]
    NoPages,
    /// The writer met a command the classification that admitted the page rules out: a clip or
    /// soft mask the list does not hold, a tiled region the table does not hold or holds as
    /// another part, or a tiling whose brush the table admitted and the writer cannot state. Each
    /// is the two disagreeing, never a property of the document alone.
    #[error("page {0}: the writer disagrees with the classification that admitted a command")]
    Inconsistent(usize),
    /// The oracle could not draw a fallback.
    #[error("page {page}: the oracle could not draw a fallback: {reason}")]
    Raster {
        /// Which page.
        page: usize,
        /// The rasteriser's own words.
        reason: String,
    },
    /// A fallback's PNG could not be encoded.
    #[error("a PNG part could not be encoded: {0}")]
    Png(String),
    /// The archive could not be written.
    #[error(transparent)]
    Zip(#[from] ZipError),
    /// A sheet names a page the job does not hold, or a page is on no sheet or on two (ADR 4869).
    #[error("page {0} is not on exactly one sheet")]
    Placement(usize),
}

/// ECMA-388 section 18.2's Table 18–1: "Total number of elements in all resource dictionaries of an
/// individual page", 10 000.
const MOST_RESOURCES: usize = 10_000;

/// Writes `pages` as one XPS package with `ticket` as its job's `PrintTicket`, as `options` asks:
/// each page on a sheet of its own size, at its own size.
///
/// # Errors
///
/// [`WriteError`]: no pages, a list naming a table entry it does not hold, a fallback the oracle
/// refused to draw, or a package past what a ZIP without ZIP64 states.
pub fn write(
    pages: &[PageToWrite<'_>],
    ticket: &Ticket,
    options: &Options,
) -> Result<Written, WriteError> {
    let sheets: Vec<SheetToWrite> = pages
        .iter()
        .enumerate()
        .map(|(index, page)| SheetToWrite::own(index, page.list))
        .collect();
    write_sheets(pages, &sheets, ticket, options)
}

/// One sheet of paper: its size, the pages placed on it, and the paper it asks for (ADR 4869).
#[derive(Debug, Clone, PartialEq)]
pub struct SheetToWrite {
    /// The sheet's width and height in points: its `FixedPage`'s, in 1/96 inch.
    pub size: (f32, f32),
    /// The pages on it, in the order they are drawn.
    pub cells: Vec<PlacedPage>,
    /// The paper its own `PrintTicket` asks for, where the job takes each page's paper from the
    /// page (`--paper=auto`, ADR 4870); `None` leaves the job's.
    pub media: Option<crate::ticket::SheetMedia>,
}

/// One page on a sheet: which page, where, and at what scale — [`crate::sheet::cell`]'s answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedPage {
    /// The index into the job's pages.
    pub page: usize,
    /// Where the page's lower-left corner lands, in points from the sheet's lower-left corner.
    pub origin: (f32, f32),
    /// How large the page is drawn: §12.5.6.22's B without rotation, 1 at its own size.
    pub scale: f32,
}

impl SheetToWrite {
    /// The page at index `page` alone, on a sheet of its own size, at its own size.
    #[must_use]
    pub fn own(page: usize, list: &DisplayList) -> Self {
        Self {
            size: (list.page_size.width, list.page_size.height),
            cells: vec![PlacedPage {
                page,
                origin: (0.0, 0.0),
                scale: 1.0,
            }],
            media: None,
        }
    }

    /// Whether this is a page on its own paper at its own size, the identity placement.
    fn is_own(&self, pages: &[PageToWrite<'_>]) -> bool {
        match self.cells.as_slice() {
            [cell] => {
                cell.origin == (0.0, 0.0)
                    && cell.scale.to_bits() == 1.0_f32.to_bits()
                    && pages.get(cell.page).is_some_and(|page| {
                        self.size == (page.list.page_size.width, page.list.page_size.height)
                    })
            }
            _ => false,
        }
    }
}

/// Page `index` and its glyph table, taken: [`each_page_once`] has held every page to one sheet,
/// so a table already taken is a page named twice.
fn page_and_table<'p, 'a>(
    pages: &'p [PageToWrite<'a>],
    tables: &mut [Option<PageGlyphs>],
    index: usize,
) -> Result<(&'p PageToWrite<'a>, PageGlyphs), WriteError> {
    let page = pages.get(index).ok_or(WriteError::Placement(index))?;
    let table = tables.get_mut(index).and_then(Option::take);
    Ok((page, table.ok_or(WriteError::Placement(index))?))
}

/// Points in page units, 1/96 inch.
fn units(points: f32) -> f64 {
    f64::from(points) * names::UNITS_PER_POINT
}

/// Each relationship once, in the order first named: a sheet relates a part once, however many of
/// its pages name it.
fn once(relationships: &mut Vec<(&'static str, String)>) {
    let mut seen = BTreeSet::new();
    relationships.retain(|relationship| seen.insert(relationship.clone()));
}

/// A page's counts added to the job's: its colours, its glyphs and its images, each by the page.
fn tally_page(
    index: usize,
    written: &WrittenPage,
    (colours, glyphs, passed): (&mut ColoursSent, &mut GlyphsAsPaths, &mut ImagesPassed),
) {
    colours.native = colours.native.saturating_add(written.native);
    for (reason, count) in &written.as_srgb {
        colours.as_srgb.push((index, *reason, *count));
    }
    glyphs.in_runs = glyphs.in_runs.saturating_add(written.in_runs);
    for (reason, count) in &written.as_paths {
        glyphs.as_paths.push((index, *reason, *count));
    }
    passed.as_jpeg = passed.as_jpeg.saturating_add(written.as_jpeg);
    for (reason, count) in &written.as_png {
        passed.as_png.push((index, *reason, *count));
    }
}

/// The parts a page requires, as its sheet's relationships: its fonts (each marked used), its
/// images and its profiles.
fn required(
    written: &WrittenPage,
    font_parts: &[(String, Vec<u8>)],
    fonts_used: &mut BTreeSet<usize>,
    profiles: &ProfileParts,
) -> Vec<(&'static str, String)> {
    let mut relationships = Vec::new();
    for font in &written.fonts {
        if let Some((name, _)) = font_parts.get(*font) {
            relationships.push((names::REQUIRED_RESOURCE, name.clone()));
            fonts_used.insert(*font);
        }
    }
    for name in &written.images {
        relationships.push((names::REQUIRED_RESOURCE, format!("/{name}")));
    }
    // [M2.10]: "The profile URI MUST be added as a Required Resource relationship to the
    // FixedPage part".
    for profile in &written.profiles {
        if let Some(name) = profiles.name(*profile) {
            relationships.push((names::REQUIRED_RESOURCE, name.to_owned()));
        }
    }
    relationships
}

/// A sheet's `FixedPage` part and its relationships part. Every page relates a ticket, its own or
/// the empty one, so every page has the relationships part.
fn page_parts(
    number: usize,
    markup: String,
    relationships: &[(&'static str, String)],
) -> [(Entry, bool); 2] {
    [
        (
            Entry {
                name: names::page(number).trim_start_matches('/').to_owned(),
                data: markup.into_bytes(),
            },
            false,
        ),
        (
            Entry {
                name: names::page_relationships(number),
                data: relationships_part(relationships).into_bytes(),
            },
            false,
        ),
    ]
}

/// Every page of the job on exactly one sheet, and no sheet naming a page the job does not hold.
fn each_page_once(pages: usize, sheets: &[SheetToWrite]) -> Result<(), WriteError> {
    let mut named = vec![0_usize; pages];
    for cell in sheets.iter().flat_map(|sheet| &sheet.cells) {
        let count = named
            .get_mut(cell.page)
            .ok_or(WriteError::Placement(cell.page))?;
        *count = count.saturating_add(1);
    }
    match named.iter().position(|count| *count != 1) {
        Some(page) => Err(WriteError::Placement(page)),
        None => Ok(()),
    }
}

/// A sheet's `FixedPage`: its size and content box in page units, its pages' keyed geometries in
/// its one dictionary, and their root canvases.
fn fixed_page((width, height): (f64, f64), content: &str, resources: &str, bodies: &str) -> String {
    let mut markup = format!(
        "<FixedPage xmlns=\"{}\" xmlns:x=\"{}\" xml:lang=\"und\" Width=\"{width}\" \
         Height=\"{height}\" ContentBox=\"{content}\">",
        names::NAMESPACE,
        names::KEY_NAMESPACE,
    );
    if !resources.is_empty() {
        markup.push_str("<FixedPage.Resources><ResourceDictionary>");
        markup.push_str(resources);
        markup.push_str("</ResourceDictionary></FixedPage.Resources>");
    }
    markup.push_str(bodies);
    markup.push_str("</FixedPage>");
    markup
}

/// Where one page's root canvas puts it, and its share of its sheet's limits.
#[derive(Debug, Clone, Copy)]
struct Root {
    /// Page units per point of the page: [`names::UNITS_PER_POINT`] times the page's scale.
    scale: f64,
    /// The page's lower-left corner, in page units from the sheet's left.
    left: f64,
    /// The same corner, in page units from the sheet's top.
    top: f64,
    /// The first resource key the page may take.
    first_key: usize,
    /// How many keys it may take: its share of section 18.2's 10 000.
    most_resources: usize,
    /// How many elements it may write: its share of section 18.2's 1 000 000.
    most_elements: usize,
}

impl Root {
    /// The root of `placed` on a sheet `height` page units tall, one of `share` pages on it whose
    /// keys start at `first_key`; `None` is a page alone on its own paper at its own size, the
    /// flip and the whole of section 18.2's limits.
    fn of(placed: Option<PlacedPage>, height: f64, first_key: usize, share: usize) -> Self {
        let Some(cell) = placed else {
            return Self {
                scale: names::UNITS_PER_POINT,
                left: 0.0,
                top: height,
                first_key: 0,
                most_resources: MOST_RESOURCES,
                most_elements: MOST_ELEMENTS,
            };
        };
        let share = share.max(1);
        Self {
            scale: names::UNITS_PER_POINT * f64::from(cell.scale),
            left: f64::from(cell.origin.0) * names::UNITS_PER_POINT,
            top: height - f64::from(cell.origin.1) * names::UNITS_PER_POINT,
            first_key,
            most_resources: MOST_RESOURCES.checked_div(share).unwrap_or(MOST_RESOURCES),
            most_elements: MOST_ELEMENTS.checked_div(share).unwrap_or(MOST_ELEMENTS),
        }
    }
}

/// Writes `sheets` of `pages` as one XPS package with `ticket` as its job's `PrintTicket`, as
/// `options` asks (ADR 4869).
///
/// Each sheet is one `FixedPage` of its own size, and each page on it is a root canvas whose
/// `RenderTransform` takes the page's default user space to the sheet's page units through the
/// page's placement. The pages of one sheet share its one resource dictionary, each its own run
/// of keys, and section 18.2's per-page limits are divided between them, so that a sheet of four
/// is held to what a page of one is.
///
/// # Errors
///
/// [`WriteError`]: no pages or no sheets, a sheet naming a page the job does not hold or a page
/// named twice or not at all, a list naming a table entry it does not hold, a fallback the oracle
/// refused to draw, or a package past what a ZIP without ZIP64 states.
pub fn write_sheets(
    pages: &[PageToWrite<'_>],
    sheets: &[SheetToWrite],
    ticket: &Ticket,
    options: &Options,
) -> Result<Written, WriteError> {
    if pages.is_empty() || sheets.is_empty() {
        return Err(WriteError::NoPages);
    }
    each_page_once(pages.len(), sheets)?;
    let mut parts: Vec<(Entry, bool)> = Vec::new();
    let mut fallbacks = Vec::new();
    let mut document = format!("<FixedDocument xmlns=\"{}\">", names::NAMESPACE);
    let mut images = ImageParts::default();
    let marks: Vec<&[pdf_render::GlyphMark]> = pages.iter().map(|page| page.glyphs).collect();
    let (fonts, mut tables) = runs::collect(&marks);
    for (table, page) in tables.iter_mut().zip(pages) {
        table.add_tiled_fills(page.tiled_fills);
    }
    let mut tables: Vec<Option<PageGlyphs>> = tables.into_iter().map(Some).collect();
    let mut glyphs = GlyphsAsPaths::default();
    let mut fonts_used = BTreeSet::new();
    let mut verdicts = Verdicts::new(options.jpeg_passthrough);
    let mut passed = ImagesPassed::default();
    let mut profiles = ProfileParts::default();
    let mut colours = ColoursSent::default();
    let mut page_tickets = Vec::new();
    for (sheet_index, sheet) in sheets.iter().enumerate() {
        let number = sheet_index.saturating_add(1);
        let (width, height) = (units(sheet.size.0), units(sheet.size.1));
        let (own, share) = (sheet.is_own(pages), sheet.cells.len().max(1));
        let (mut bodies, mut resources) = (String::new(), String::new());
        let (mut next_key, mut boxes) = (0_usize, Vec::new());
        // §14.11.5 selects one intent for a page; a sheet's device profile is its pages' one, and
        // none where they name two, or where one of them names none.
        let mut device_profile: Option<Option<usize>> = None;
        let mut relationships = Vec::new();
        for cell in &sheet.cells {
            let (page, table) = page_and_table(pages, &mut tables, cell.page)?;
            let root = Root::of((!own).then_some(*cell), height, next_key, share);
            let written = PageWriter::page(
                (cell.page, root),
                page,
                (&mut images, &mut verdicts),
                table,
                &fonts.parts,
                options.native_colour.then_some(&mut profiles),
                *options,
            )?;
            next_key = next_key.saturating_add(written.resources.1);
            tally_page(
                cell.page,
                &written,
                (&mut colours, &mut glyphs, &mut passed),
            );
            relationships.extend(required(&written, &fonts.parts, &mut fonts_used, &profiles));
            device_profile = Some(match device_profile {
                Some(sheet) if sheet != written.device_profile => None,
                _ => written.device_profile,
            });
            if !own {
                boxes.push(placed_box(page.list, root, width, height));
            }
            resources.push_str(&written.resources.0);
            bodies.push_str(&written.markup);
            fallbacks.extend(written.fallbacks);
        }
        if !own {
            once(&mut relationships);
        }
        let alone = own
            .then(|| sheet.cells.first().and_then(|cell| pages.get(cell.page)))
            .flatten();
        let content = alone.map_or_else(
            || union_box(&boxes, width, height),
            |page| content_box(page.list, width, height),
        );
        let markup = fixed_page((width, height), &content, &resources, &bodies);
        // Writing to a `String` cannot fail.
        let _ = write!(
            document,
            "<PageContent Source=\"{}\" Width=\"{width}\" Height=\"{height}\"/>",
            names::reference(names::DOCUMENT, &names::page(number))
        );
        let profile = device_profile.flatten().and_then(|at| profiles.name(at));
        let (relationship, ticket) = page_ticket(number, profile, sheet.media);
        if let Some(ticket) = ticket {
            page_tickets.push(relationship.1.clone());
            parts.push(ticket);
        }
        relationships.push(relationship);
        parts.extend(page_parts(number, markup, &relationships));
    }
    document.push_str("</FixedDocument>");
    let mut package = sequence_parts(ticket, document, &page_tickets);
    package.extend(parts);
    let samples_encoded = images.samples_encoded;
    package.extend(images.entries());
    colours.profiles = profiles.len();
    package.extend(profiles.entries());
    fonts_parts(&mut package, fonts.parts, &fonts_used);
    Ok(Written {
        package: zip::write(&package)?,
        fallbacks,
        glyphs,
        images: passed,
        samples_encoded,
        colours,
    })
}

/// The parts before the pages: content types, the package's relationships, the job's ticket, the
/// sequence's relationships, the sequence, the empty ticket, the document's relationships, and the
/// fixed document.
fn sequence_parts(
    ticket: &Ticket,
    document: String,
    page_tickets: &[String],
) -> Vec<(Entry, bool)> {
    let sequence = format!(
        "<FixedDocumentSequence xmlns=\"{}\"><DocumentReference Source=\"{}\"/>\
         </FixedDocumentSequence>",
        names::NAMESPACE,
        names::reference(names::SEQUENCE, names::DOCUMENT)
    );
    vec![
        (
            part(names::CONTENT_TYPES, content_types(page_tickets)),
            false,
        ),
        (
            part(
                names::ROOT_RELATIONSHIPS,
                relationships_part(&[(names::START_PART, names::SEQUENCE.to_owned())]),
            ),
            false,
        ),
        // Section 17.1: the ticket "SHOULD be written to the package before the part to which
        // [it is] attached" \[S10.2], and the relationship attaching it before that part or close
        // to it \[S10.3], so that a consumer reading the package as it arrives has the job's
        // settings before its first page.
        (part(names::TICKET, ticket.markup()), false),
        (
            part(
                names::SEQUENCE_RELATIONSHIPS,
                relationships_part(&[(names::PRINT_TICKET, names::TICKET.to_owned())]),
            ),
            false,
        ),
        (part(names::SEQUENCE, sequence), false),
        // Section 17.1: a part for which "no `PrintTicket` settings are specified" is attached an
        // empty one, before the part or close to it \[S10.4], and section 17.1.1 shares one among
        // every part that attaches one \[S10.6]. The document states no setting; the pages that
        // state none relate the same part (ADR 4806).
        (part(names::EMPTY_TICKET, crate::ticket::empty()), false),
        (
            part(
                names::DOCUMENT_RELATIONSHIPS,
                relationships_part(&[(names::PRINT_TICKET, names::EMPTY_TICKET.to_owned())]),
            ),
            false,
        ),
        (part(names::DOCUMENT, document), false),
    ]
}

/// Each font a page names, obfuscated as its `OS/2` table's Editable `fsType` requires (section
/// 9.1.7.2's Table 9–7 \[M2.46], section 9.1.7.3; ADR 4551). A font only regions drew from is not
/// written.
fn fonts_parts(
    package: &mut Vec<(Entry, bool)>,
    fonts: Vec<(String, Vec<u8>)>,
    used: &BTreeSet<usize>,
) {
    for (index, (name, bytes)) in fonts.into_iter().enumerate() {
        if used.contains(&index) {
            package.push((
                Entry {
                    name: name.trim_start_matches('/').to_owned(),
                    data: bytes,
                },
                false,
            ));
        }
    }
}

/// Page `number`'s own ticket naming the profile part `profile` as section 15.1.7's output-ready
/// profile, and the page's relationship to it. A page-level intent may differ from page to page
/// (§14.11.5), and the Print Schema setting is page-scoped (ADR 4705); section 9.1.9 attaches at
/// most one ticket to a part \[M2.59], and a page has no other.
///
/// A page that names no device profile states no setting, and section 17.1 attaches it the empty
/// ticket \[S10.4], the one part the document shares (section 17.1.1 \[S10.6]; ADR 4806), with no
/// part of its own.
fn page_ticket(
    number: usize,
    profile: Option<&str>,
    media: Option<crate::ticket::SheetMedia>,
) -> ((&'static str, String), Option<(Entry, bool)>) {
    if profile.is_none() && media.is_none() {
        return ((names::PRINT_TICKET, names::EMPTY_TICKET.to_owned()), None);
    }
    let name = names::page_ticket(number);
    let entry = part(&name, crate::ticket::page(profile, media));
    ((names::PRINT_TICKET, name), Some((entry, false)))
}

/// The one member of `set`, or `None` where it has none or several: §14.11.5 selects one intent
/// for a page, so a page names at most one device profile, and were it ever two, neither is the
/// device's.
fn the_one(set: &BTreeSet<usize>) -> Option<usize> {
    match set.len() {
        1 => set.first().copied(),
        _ => None,
    }
}

fn part(name: &str, text: String) -> Entry {
    Entry {
        name: name.trim_start_matches('/').to_owned(),
        data: text.into_bytes(),
    }
}

/// ECMA-376 Part 2's content types part: one default per extension this writer uses, and the job's
/// ticket, the empty one and each page's own by name, since `.xml` names nothing.
fn content_types(page_tickets: &[String]) -> String {
    let mut types = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"fdseq\" ContentType=\"application/vnd.ms-package.xps-fixeddocumentsequence+xml\"/>\
         <Default Extension=\"fdoc\" ContentType=\"application/vnd.ms-package.xps-fixeddocument+xml\"/>\
         <Default Extension=\"fpage\" ContentType=\"application/vnd.ms-package.xps-fixedpage+xml\"/>\
         <Default Extension=\"png\" ContentType=\"image/png\"/>\
         <Default Extension=\"jpg\" ContentType=\"image/jpeg\"/>\
         <Default Extension=\"{}\" ContentType=\"{}\"/>\
         <Default Extension=\"{}\" ContentType=\"{}\"/>\
         <Override PartName=\"{}\" ContentType=\"{TICKET_TYPE}\"/>\
         <Override PartName=\"{}\" ContentType=\"{TICKET_TYPE}\"/>",
        names::FONT_EXTENSION,
        names::OBFUSCATED_FONT,
        native::PROFILE_EXTENSION,
        native::PROFILE_CONTENT_TYPE,
        names::TICKET,
        names::EMPTY_TICKET
    );
    for ticket in page_tickets {
        let _ = write!(
            types,
            "<Override PartName=\"{ticket}\" ContentType=\"{TICKET_TYPE}\"/>"
        );
    }
    types.push_str("</Types>");
    types
}

/// A `PrintTicket` part's content type (ECMA-388 Annex's content-type table).
const TICKET_TYPE: &str = "application/vnd.ms-printing.printticket+xml";

fn relationships_part(relationships: &[(&str, String)]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (index, (kind, target)) in relationships.iter().enumerate() {
        let _ = write!(
            out,
            "<Relationship Id=\"R{index}\" Type=\"{kind}\" Target=\"{target}\"/>"
        );
    }
    out.push_str("</Relationships>");
    out
}

/// The page's size in section 10.3's units, 1/96 inch, as `f64` so that the reader's conversion
/// back to points returns the list's `f32` exactly.
/// The rectangle a page placed by `root` covers on a sheet `width` by `height` page units, as
/// `x, y, width, height` from the sheet's top left: its content clip where it has one, else the
/// page, and no more of it than the sheet holds (ADR 4869).
fn placed_box(list: &DisplayList, root: Root, width: f64, height: f64) -> [f64; 4] {
    let (min, max) = list.content_clip().map_or(
        (
            (0.0, 0.0),
            (
                f64::from(list.page_size.width),
                f64::from(list.page_size.height),
            ),
        ),
        |clip| {
            (
                (f64::from(clip.min.x), f64::from(clip.min.y)),
                (f64::from(clip.max.x), f64::from(clip.max.y)),
            )
        },
    );
    // The root canvas's own arithmetic: x to the right from `left`, y down from `top`.
    let left = (root.left + min.0 * root.scale).clamp(0.0, width);
    let right = (root.left + max.0 * root.scale).clamp(0.0, width);
    let top = (root.top - max.1 * root.scale).clamp(0.0, height);
    let bottom = (root.top - min.1 * root.scale).clamp(0.0, height);
    [left, top, right, bottom]
}

/// Section 10.3.2's `ContentBox` of a sheet holding pages that cover `boxes`: the smallest
/// rectangle holding them all, or the sheet where they cover it or admit nothing (ADR 4869).
fn union_box(boxes: &[[f64; 4]], width: f64, height: f64) -> String {
    let whole = format!("0,0,{width},{height}");
    let admitted: Vec<&[f64; 4]> = boxes
        .iter()
        .filter(|[left, top, right, bottom]| left < right && top < bottom)
        .collect();
    let Some(first) = admitted.first() else {
        return whole;
    };
    let [mut left, mut top, mut right, mut bottom] = **first;
    for [l, t, r, b] in admitted {
        left = left.min(*l);
        top = top.min(*t);
        right = right.max(*r);
        bottom = bottom.max(*b);
    }
    if left <= 0.0 && top <= 0.0 && right >= width && bottom >= height {
        return whole;
    }
    format!("{left},{top},{},{}", right - left, bottom - top)
}

/// Section 10.3.2's `ContentBox` of a page `width` by `height` units: "the area of the page that
/// contains imageable content", whose statement is "RECOMMENDED" \[S3.1] (ADR 4807).
///
/// The imageable content is what §14.11.2.1's boundary — the list's content clip, which the root
/// canvas clips to — admits, so the box is that boundary within the page, in 1/96 inch from the
/// page's top left. Where the boundary covers the page, or admits nothing of it, the box is the
/// default, `0,0,Width,Height`, written in the page's own numbers so that it is exactly the page.
///
/// \[M3.11] to \[M3.14] hold by construction: the origin is at least zero and less than the page's
/// size, and an extent is the far edge less the origin, the far edge at most the page's, in the
/// double precision the check `ContentWidth ≤ Width − ContentOriginX` is made in; rounding is
/// monotone, so the extent is at most what the check computes. A consumer that broke that by
/// computing in less would ignore the box for the default \[S3.3], which is the page itself, so no
/// box written here moves a mark.
fn content_box(list: &DisplayList, width: f64, height: f64) -> String {
    let whole = format!("0,0,{width},{height}");
    let Some(clip) = list.content_clip() else {
        return whole;
    };
    let scale = names::UNITS_PER_POINT;
    let page_height = f64::from(list.page_size.height);
    // The list's space is y-up from the page's bottom left; the page's is y-down from its top left.
    let left = (f64::from(clip.min.x) * scale).max(0.0);
    let top = ((page_height - f64::from(clip.max.y)) * scale).max(0.0);
    let right = (f64::from(clip.max.x) * scale).min(width);
    let bottom = ((page_height - f64::from(clip.min.y)) * scale).min(height);
    let admits = left < right && top < bottom && left < width && top < height;
    let covers = left <= 0.0 && top <= 0.0 && right >= width && bottom >= height;
    if !admits || covers {
        return whole;
    }
    format!("{left},{top},{},{}", right - left, bottom - top)
}

/// The job's image parts, one for each distinct image whatever the pages that paint it (ADR 4511).
///
/// An image is its part's bytes — the PNG of the samples the oracle places, or the document's own
/// codestream — so two uses are one part exactly where they would write the same bytes. The digest
/// is `DefaultHasher::new`'s, whose keys are fixed, and a digest's parts are compared byte for byte.
///
/// A list's own samples are also keyed before they are encoded (ADR 4571): by the `Arc` they are
/// shared through, and then by their content, so an image the pages paint again names its part
/// without a second PNG encoding. The PNG encoder is a function of the samples and their size
/// alone, so samples that compare equal would have written the same bytes and the same part.
#[derive(Default)]
struct ImageParts {
    parts: Vec<(String, Vec<u8>)>,
    by_digest: HashMap<u64, Vec<usize>>,
    by_samples: SamplesKey,
    /// [`Written::samples_encoded`].
    samples_encoded: usize,
}

/// A list's own samples and the PNG part each was written as.
///
/// Every `Arc` keyed by its address is held here, so the address cannot be reused by another
/// allocation while the table lives; the lists hold the same samples for the whole write, so this
/// keeps nothing alive that would not be.
#[derive(Default)]
struct SamplesKey {
    /// The samples' address, width, height and layout to their part.
    ///
    /// The layout is the key's because one buffer read in two layouts is two parts: a stencil's
    /// coverage painted in two colours shares its bytes and is two PNGs (ADR 6453).
    by_identity: HashMap<(usize, u32, u32, SampleLayout), usize>,
    /// A fixed-key digest of width, height, layout and samples to the samples written with it.
    by_content: HashMap<u64, Vec<SamplesPart>>,
    /// Each `Arc` found by content under another address, held for its address.
    held: Vec<Arc<Vec<u8>>>,
}

/// One list's samples written as a PNG part.
struct SamplesPart {
    width: u32,
    height: u32,
    layout: SampleLayout,
    samples: Arc<Vec<u8>>,
    part: usize,
}

impl SamplesKey {
    fn identity(image: &Image) -> (usize, u32, u32, SampleLayout) {
        (
            Arc::as_ptr(&image.data).cast::<u8>() as usize,
            image.width,
            image.height,
            image.layout,
        )
    }

    /// The part already written for `image`'s samples, by identity and then by content; else the
    /// content's digest, which [`Self::record`] files a new part under.
    fn find(&mut self, image: &Image) -> Result<usize, u64> {
        let identity = Self::identity(image);
        if let Some(&part) = self.by_identity.get(&identity) {
            return Ok(part);
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (image.width, image.height, image.layout).hash(&mut hasher);
        image.data.hash(&mut hasher);
        let digest = hasher.finish();
        let found = self.by_content.get(&digest).and_then(|bucket| {
            bucket.iter().find(|entry| {
                entry.width == image.width
                    && entry.height == image.height
                    && entry.layout == image.layout
                    && *entry.samples == *image.data
            })
        });
        let Some(part) = found.map(|entry| entry.part) else {
            return Err(digest);
        };
        self.held.push(Arc::clone(&image.data));
        self.by_identity.insert(identity, part);
        Ok(part)
    }

    /// Files `image`'s samples under `digest` as written to `part`.
    fn record(&mut self, image: &Image, digest: u64, part: usize) {
        self.by_content
            .entry(digest)
            .or_default()
            .push(SamplesPart {
                width: image.width,
                height: image.height,
                layout: image.layout,
                samples: Arc::clone(&image.data),
                part,
            });
        self.by_identity.insert(Self::identity(image), part);
    }

    /// Forgets the parts made since there were `count`.
    fn truncate(&mut self, count: usize) {
        for bucket in self.by_content.values_mut() {
            bucket.retain(|entry| entry.part < count);
        }
        self.by_identity.retain(|_, part| *part < count);
    }
}

impl ImageParts {
    /// The PNG part of a list's own samples, encoded only where no part holds them yet.
    fn png_of_samples(&mut self, image: &Image) -> Result<String, WriteError> {
        let found = self.by_samples.find(image);
        if let Ok(part) = found
            && let Some((name, _)) = self.parts.get(part)
        {
            return Ok(name.clone());
        }
        let png = encode(image)?;
        self.samples_encoded = self.samples_encoded.saturating_add(1);
        let (part, name) = self.part_for(png, ImagePart::Png);
        if let Err(digest) = found {
            self.by_samples.record(image, digest, part);
        }
        Ok(name)
    }

    /// The part holding `bytes`, made where none does yet.
    fn name_for(&mut self, bytes: Vec<u8>, kind: ImagePart) -> String {
        self.part_for(bytes, kind).1
    }

    /// The part holding `bytes`, its index and its name, made where none does yet.
    fn part_for(&mut self, bytes: Vec<u8>, kind: ImagePart) -> (usize, String) {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut hasher);
        let digest = hasher.finish();
        let known = self.by_digest.entry(digest).or_default();
        if let Some(found) = known.iter().find_map(|index| {
            self.parts
                .get(*index)
                .filter(|(_, data)| *data == bytes)
                .map(|(name, _)| (*index, name.clone()))
        }) {
            return found;
        }
        let index = self.parts.len();
        let name = match kind {
            ImagePart::Png => names::image(index),
            ImagePart::Jpeg => names::jpeg_image(index),
        };
        known.push(index);
        self.parts.push((name.clone(), bytes));
        (index, name)
    }

    /// The parts as the package's entries, in the order they were made.
    fn entries(self) -> impl Iterator<Item = (Entry, bool)> {
        self.parts
            .into_iter()
            .map(|(name, data)| (Entry { name, data }, true))
    }

    /// Forgets the parts made since there were `count`: a page that became one raster.
    fn truncate(&mut self, count: usize) {
        self.parts.truncate(count);
        self.by_samples.truncate(count);
        for indices in self.by_digest.values_mut() {
            indices.retain(|index| *index < count);
        }
    }
}

/// One page's markup, the image parts it names and its fallbacks.
struct WrittenPage {
    /// The page's root canvas and everything in it.
    markup: String,
    /// Its keyed geometries, each a `PathGeometry`, for the sheet's one dictionary, and how many
    /// keys they took from its [`Root::first_key`].
    resources: (String, usize),
    images: Vec<String>,
    fallbacks: Vec<Fallback>,
    /// The job's fonts its runs name.
    fonts: BTreeSet<usize>,
    in_runs: usize,
    as_paths: Vec<(GlyphAsPath, usize)>,
    as_jpeg: usize,
    as_png: Vec<(ImageAsPng, usize)>,
    /// The job's profile parts its colours name.
    profiles: BTreeSet<usize>,
    /// The profile part of the output intent its `DeviceCMYK` colours were written under, which
    /// its own `PrintTicket` names (ADR 4705).
    device_profile: Option<usize>,
    native: usize,
    as_srgb: Vec<(ColourAsSrgb, usize)>,
}

/// What a run of the top-level commands becomes.
enum Item {
    /// The command at this index, as markup.
    Vector(usize),
    /// The oracle's raster of everything through `last`, over `pixels` (device x0, y0, x1, y1).
    Region {
        last: usize,
        construct: Construct,
        pixels: [u32; 4],
    },
    /// The tiles of the side table's tiled region `place` as its outline filled with the
    /// pattern's brush, a glyph's beside a run of its text (ADRs 4981 and 5031).
    Tiled { place: usize },
}

/// A geometry the page states once in its resource dictionary.
#[derive(Clone, PartialEq)]
struct Shared {
    path: Arc<Path>,
    rule: FillRule,
    uses: usize,
    key: Option<usize>,
}

/// Which image writer an image part comes from.
#[derive(Debug, Clone, Copy)]
enum ImagePart {
    /// Section 9.1.5.2's PNG of the oracle's samples (ADR 4426 point 2).
    Png,
    /// Section 9.1.5.1's JPEG, the document's codestream (ADR 4493).
    Jpeg,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one of `Options`' yes-or-no answers, or one state of the page being written"
)]
struct PageWriter<'a> {
    index: usize,
    list: &'a DisplayList,
    target: TargetSpec,
    /// Where the page's root canvas puts it on its sheet, and its share of the sheet's limits.
    root: Root,
    out: String,
    /// The keyed geometries, written into the sheet's dictionary rather than into `out`.
    resources: String,
    keys: usize,
    images: Vec<String>,
    image_parts: &'a mut ImageParts,
    verdicts: &'a mut Verdicts,
    image_marks: &'a [pdf_render::ImageMark],
    as_jpeg: usize,
    as_png: Vec<ImageAsPng>,
    fallbacks: Vec<Fallback>,
    shared: HashMap<u64, Vec<Shared>>,
    elements: usize,
    table: PageGlyphs,
    font_parts: &'a [(String, Vec<u8>)],
    run: Option<Run>,
    /// Inside a tiled region's brush, the clip the tiling was drawn inside: every clip from it
    /// outward is the region's outline and what encloses it, or for a stroke the clip in force,
    /// which the `<Path>` the brush paints and the canvases around it state, so a command's chain
    /// is written from the clip below it (ADRs 4981 and 5045).
    floor: Option<ClipId>,
    /// How many tiled regions' brushes enclose what is written: a glyph inside one is painted
    /// once a copy and a tile, so it is not text the page states once.
    in_brush: usize,
    /// Whether the tiled glyphs keep their tiles, because their brushes took the page past section
    /// 18.2's element count.
    tiles_given_up: bool,
    fonts: BTreeSet<usize>,
    in_runs: usize,
    /// The job's profile parts, where it asked for native colour.
    profile_parts: Option<&'a mut ProfileParts>,
    colours: PageColours<'a>,
    /// The profile parts this page's colours name.
    profiles: BTreeSet<usize>,
    /// Of those, the ones a mark names as its output intent's (§14.11.5, ADR 4665).
    device_profiles: BTreeSet<usize>,
    native: usize,
    as_srgb: Vec<ColourAsSrgb>,
    /// How many enclosing scopes compose what is written in them: group canvases below an opacity
    /// of one, and opacity masks.
    composed: usize,
    /// [`Options::context_colour_in_runs`].
    context_colour_in_runs: bool,
    /// [`Options::tiled_brush_in_runs`].
    tiled_brush_in_runs: bool,
    /// [`Options::tiled_paths_as_brushes`].
    tiled_paths_as_brushes: bool,
    /// The page's transfer, where it is one affine map every colour written is taken through
    /// (`classify::affine_transfer`, ADR 4965).
    transfer: Option<classify::AffineTransfer>,
    /// [`Options::band_pixels`].
    band_pixels: Option<NonZeroU64>,
    /// What the oracle's regions of this page share.
    regions: Regions,
}

/// What the regions of one page are drawn from, each made when a region first asks (ADR 10212).
#[derive(Default)]
struct Regions {
    /// The page's commands by where they can mark; `None` in it for a list drawn whole.
    near: OnceCell<Option<Near>>,
    /// The page's list with no command in it, which is given a region's own commands while the
    /// oracle draws them: the clips, masks and images they name are the page's.
    tables: Option<DisplayList>,
}

impl<'a> PageWriter<'a> {
    fn page(
        (index, root): (usize, Root),
        page: &PageToWrite<'a>,
        (image_parts, verdicts): (&'a mut ImageParts, &'a mut Verdicts),
        table: PageGlyphs,
        font_parts: &'a [(String, Vec<u8>)],
        profile_parts: Option<&'a mut ProfileParts>,
        options: Options,
    ) -> Result<WrittenPage, WriteError> {
        let Options {
            context_colour_in_runs,
            tiled_brush_in_runs,
            raster,
            band_pixels,
            ..
        } = options;
        let first_image = image_parts.parts.len();
        let first_profile = profile_parts.as_ref().map_or(0, |parts| parts.len());
        let colours = profile_parts.as_ref().map(|_| page.colours);
        let mut writer = PageWriter {
            index,
            list: page.list,
            target: page.target,
            root,
            out: String::new(),
            resources: String::new(),
            keys: 0,
            images: Vec::new(),
            image_parts,
            verdicts,
            image_marks: page.images,
            as_jpeg: 0,
            as_png: Vec::new(),
            fallbacks: Vec::new(),
            shared: HashMap::new(),
            elements: 0,
            table,
            font_parts,
            run: None,
            floor: None,
            in_brush: 0,
            tiles_given_up: false,
            fonts: BTreeSet::new(),
            in_runs: 0,
            profile_parts,
            colours: colours.map_or_else(PageColours::default, PageColours::new),
            profiles: BTreeSet::new(),
            device_profiles: BTreeSet::new(),
            native: 0,
            as_srgb: Vec::new(),
            composed: 0,
            context_colour_in_runs,
            tiled_brush_in_runs,
            tiled_paths_as_brushes: options.tiled_paths_as_brushes,
            transfer: classify::affine_transfer(page.list, &page.target),
            band_pixels,
            regions: Regions::default(),
        };
        let plan = match classify::page_state(page.list, &page.target) {
            _ if raster => Err(Construct::Asked),
            Some(construct) => Err(construct),
            None => writer.plan(&BTreeSet::new()),
        };
        let refused = match plan {
            Ok(plan) => {
                writer.vector_page_within_its_elements(&plan, (first_image, first_profile))?
            }
            Err(construct) => Some(construct),
        };
        if let Some(construct) = refused {
            writer.start_again((first_image, first_profile));
            writer.whole_page(construct)?;
        }
        let mut as_paths = tally(&writer.table.refused);
        let unwritten = writer
            .table
            .named
            .saturating_sub(writer.table.refused.len())
            .saturating_sub(writer.in_runs);
        if unwritten > 0 {
            as_paths.insert(GlyphAsPath::NotAGlyphFill, unwritten);
        }
        let mut as_srgb = tally(&writer.as_srgb);
        let unwritten = writer
            .colours
            .named
            .saturating_sub(writer.native)
            .saturating_sub(writer.as_srgb.len());
        if unwritten > 0 {
            as_srgb.insert(ColourAsSrgb::NotWritten, unwritten);
        }
        Ok(WrittenPage {
            device_profile: the_one(&writer.device_profiles),
            profiles: writer.profiles,
            native: writer.native,
            as_srgb: as_srgb.into_iter().collect(),
            markup: writer.out,
            resources: (writer.resources, writer.keys),
            images: writer.images,
            fallbacks: writer.fallbacks,
            fonts: writer.fonts,
            in_runs: writer.in_runs,
            as_paths: as_paths.into_iter().collect(),
            as_jpeg: writer.as_jpeg,
            as_png: tally(&writer.as_png).into_iter().collect(),
        })
    }

    /// Forgets everything the page's markup wrote, from the job's first image and profile parts of
    /// this page on, so that it can be written again.
    fn start_again(&mut self, (first_image, first_profile): (usize, usize)) {
        self.image_parts.truncate(first_image);
        self.images.clear();
        self.as_jpeg = 0;
        self.as_png.clear();
        self.fallbacks.clear();
        self.shared.clear();
        // The dictionary is written anew from the page's first key, and a key stated twice in one
        // is not a dictionary a consumer can read.
        self.resources.clear();
        self.keys = 0;
        self.elements = 0;
        self.run = None;
        self.fonts.clear();
        self.in_runs = 0;
        if let Some(parts) = self.profile_parts.as_mut() {
            parts.truncate(first_profile);
        }
        self.profiles.clear();
        self.device_profiles.clear();
        self.native = 0;
        self.as_srgb.clear();
        self.out.clear();
    }

    /// Writes the page from `plan`, within section 18.2's Table 18–1 "Total number of elements per
    /// page". Where the markup passes it and the page's meshes carry the excess, the largest meshes
    /// become their regions, one by one, until the rest holds, and the page is written again (ADR
    /// 4878): each mesh then keeps the markup the rest of its page leaves it. `Some` where the page
    /// must be one raster: the page past the count without its meshes, or past half its area in
    /// regions once they are given up.
    fn vector_page_within_its_elements(
        &mut self,
        plan: &[Item],
        first: (usize, usize),
    ) -> Result<Option<Construct>, WriteError> {
        // A page written twice reads its glyph table twice, and the first write takes from it.
        let table = self.table.clone();
        if self.vector_page(plan)? {
            return Ok(None);
        }
        // Brushes repeat each cell's markup once a glyph; a page they take past the count keeps
        // its tiles instead, as it did before they were written, and is written again (ADR 4981).
        if plan.iter().any(|item| matches!(item, Item::Tiled { .. })) {
            self.tiles_given_up = true;
            self.start_again(first);
            self.table = table;
            let plan = match self.plan(&BTreeSet::new()) {
                Ok(plan) => plan,
                Err(construct) => return Ok(Some(construct)),
            };
            return self.vector_page_within_its_elements(&plan, first);
        }
        let context = classify::Context {
            list: self.list,
            target: self.target,
        };
        let mut meshes: Vec<(usize, usize)> = plan
            .iter()
            .filter_map(|item| match item {
                Item::Vector(index) => self
                    .list
                    .commands()
                    .get(*index)
                    .map(|command| (context.mesh_elements(command), *index)),
                Item::Region { .. } | Item::Tiled { .. } => None,
            })
            .filter(|(elements, _)| *elements > 0)
            .collect();
        meshes.sort_unstable_by(|a, b| b.cmp(a));
        let mut left = self.elements;
        let mut given_up = BTreeSet::new();
        for (elements, index) in meshes {
            if left <= self.root.most_elements {
                break;
            }
            given_up.insert(index);
            left = left.saturating_sub(elements);
        }
        if given_up.is_empty() || left > self.root.most_elements {
            return Ok(Some(Construct::PastTheLimits));
        }
        let plan = match self.plan(&given_up) {
            Ok(plan) => plan,
            Err(construct) => return Ok(Some(construct)),
        };
        self.start_again(first);
        self.table = table;
        Ok((!self.vector_page(&plan)?).then_some(Construct::PastTheLimits))
    }

    /// The top-level commands as vectors and regions, or the construct that makes the whole page
    /// one raster because its regions cover more than half of it (ADR 4427 point 1). Each command
    /// `given_up` names is a mesh's region (ADR 4878).
    fn plan(&self, given_up: &BTreeSet<usize>) -> Result<Vec<Item>, Construct> {
        let context = classify::Context {
            list: self.list,
            target: self.target,
        };
        let mut plan: Vec<Item> = Vec::new();
        let mut covered = 0_u64;
        let (tiled, _) = self.tiled_plan();
        let mut through: Option<usize> = None;
        for (index, command) in self.list.commands().iter().enumerate() {
            if through.is_some_and(|last| index <= last) {
                continue;
            }
            if let Some(&(last, place)) = tiled.get(&index) {
                plan.push(Item::Tiled { place });
                through = Some(last);
                continue;
            }
            let found = if given_up.contains(&index) {
                Some(Construct::Shading)
            } else {
                context.fallback(command, 1)
            };
            let Some(construct) = found else {
                plan.push(Item::Vector(index));
                continue;
            };
            let bounds = self.device_bounds(command);
            if let Some(Item::Region { last, pixels, .. }) = plan.last_mut()
                && last.checked_add(1) == Some(index)
            {
                *last = index;
                *pixels = union(*pixels, bounds);
                continue;
            }
            plan.push(Item::Region {
                last: index,
                construct,
                pixels: bounds,
            });
        }
        for item in &plan {
            if let Item::Region { pixels, .. } = item {
                covered = covered.saturating_add(area(*pixels));
            }
        }
        let page = u64::from(self.target.width).saturating_mul(u64::from(self.target.height));
        if covered.saturating_mul(2) > page {
            let construct = plan.iter().find_map(|item| match item {
                Item::Region { construct, .. } => Some(*construct),
                Item::Vector(_) | Item::Tiled { .. } => None,
            });
            return Err(construct.unwrap_or(Construct::PastTheLimits));
        }
        Ok(plan)
    }

    /// The command's extent in the job's pixels, a pixel wider on each side for anti-aliasing,
    /// clamped to the raster; the whole raster where the command cannot say.
    fn device_bounds(&self, command: &Command) -> [u32; 4] {
        let whole = [0, 0, self.target.width, self.target.height];
        let Some(rect) = classify::extent(command, self.target.transform) else {
            return whole;
        };
        let clamp = |value: f32, most: u32| -> u32 {
            let value = value.clamp(0.0, float(most));
            // In 0..=most after the clamp, and `most` is a raster extent below 2^24.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to 0..=most above"
            )]
            let pixels = value as u32;
            pixels
        };
        [
            clamp((rect.min.x - 1.0).floor(), self.target.width),
            clamp((rect.min.y - 1.0).floor(), self.target.height),
            clamp((rect.max.x + 1.0).ceil(), self.target.width),
            clamp((rect.max.y + 1.0).ceil(), self.target.height),
        ]
    }

    /// Writes the page from its plan; `false` where the markup passed section 18.2's element count
    /// and the page must be one raster instead.
    fn vector_page(&mut self, plan: &[Item]) -> Result<bool, WriteError> {
        let (_, kept) = self.tiled_plan();
        self.table.refused.extend(kept);
        for item in plan {
            if let Item::Vector(index) = item
                && let Some(command) = self.list.commands().get(*index)
            {
                self.count_geometry(command);
            }
            if let Item::Tiled { place } = item
                && let Some(tiled) = self.table.tiled.get(*place).cloned()
                && let Ok(brush) = tiles::brush(&tiled, self.target.transform)
            {
                for _ in &brush.copies {
                    for command in tiled.tiling.cell.iter() {
                        self.count_geometry(command);
                    }
                }
            }
        }
        self.assign_keys();
        self.write_resources();
        self.open_root();
        let mut stack: Vec<Link> = Vec::new();
        for item in plan {
            match item {
                Item::Vector(index) => {
                    if let Some(command) = self.list.commands().get(*index) {
                        self.command(command, &mut stack)?;
                    }
                }
                Item::Region {
                    last,
                    construct,
                    pixels,
                } => {
                    self.close_clips(&mut stack, 0);
                    self.region(*last, *construct, *pixels, false)?;
                }
                Item::Tiled { place } => self.tiled_region(*place, &mut stack)?,
            }
        }
        self.close_clips(&mut stack, 0);
        self.strokes_left(&mut stack)?;
        self.close_clips(&mut stack, 0);
        self.out.push_str("</Canvas>");
        Ok(self.elements <= self.root.most_elements)
    }

    /// The whole page as one raster.
    fn whole_page(&mut self, construct: Construct) -> Result<(), WriteError> {
        self.open_root();
        let last = self.list.commands().len().saturating_sub(1);
        let pixels = [0, 0, self.target.width, self.target.height];
        self.region(last, construct, pixels, true)?;
        self.out.push_str("</Canvas>");
        Ok(())
    }

    /// The root canvas: the list's space into page units, and the content clip.
    ///
    /// On a page of its own at its own size the transform is the flip alone; placed on a sheet it
    /// is the flip scaled by the page's scale and moved to its cell (ADR 4869).
    fn open_root(&mut self) {
        let Root {
            scale, left, top, ..
        } = self.root;
        let _ = write!(
            self.out,
            "<Canvas RenderTransform=\"{scale},0,0,{},{left},{top}\">",
            -scale
        );
        // The sheet's `FixedPage` element, counted by each page on it as a page of its own counts it.
        self.elements = self.elements.saturating_add(2);
        if let Some(clip) = self.list.content_clip() {
            let mut path = Path::new();
            path.push(PathCommand::MoveTo(clip.min));
            path.push(PathCommand::LineTo(Point::new(clip.max.x, clip.min.y)));
            path.push(PathCommand::LineTo(clip.max));
            path.push(PathCommand::LineTo(Point::new(clip.min.x, clip.max.y)));
            path.push(PathCommand::Close);
            let _ = write!(
                self.out,
                "<Canvas.Clip><PathGeometry Figures=\"{}\"/></Canvas.Clip>",
                path_data(&path, None)
            );
            self.elements = self.elements.saturating_add(1);
        }
    }

    /// Counts each path's uses, so that one drawn twice becomes a resource.
    fn count_geometry(&mut self, command: &Command) {
        if let Some(mask) = command.mask().and_then(|id| self.list.soft_mask(id)) {
            for inner in &mask.commands {
                self.count_geometry(inner);
            }
        }
        match command {
            // A glyph a run carries is no geometry of the page's.
            Command::Fill { .. } if self.table.glyph_of(command, true).is_some() => {}
            // A path written as other figures (`figures`) is no geometry to share.
            Command::Fill {
                path, fill_rule, ..
            } if !path.collapses() => self.note(path, *fill_rule),
            // A pen on the path as it stands; the device image of a thinnest line is its own.
            Command::Stroke {
                path,
                transform,
                stroke,
                ..
            } if classify::pen(path, *transform, self.target.transform, stroke).is_some_and(
                |pen| {
                    matches!(pen.path, Cow::Borrowed(_))
                        && figures::stroked(path, pen.stroke.cap, pen.stroke.width).is_none()
                },
            ) =>
            {
                self.note(path, FillRule::EvenOdd);
            }
            Command::Group { commands, .. } => {
                for inner in commands {
                    self.count_geometry(inner);
                }
            }
            Command::Shaped { object, .. } => self.count_geometry(object),
            _ => {}
        }
    }

    fn note(&mut self, path: &Arc<Path>, rule: FillRule) {
        let entries = self.shared.entry(digest(path)).or_default();
        if let Some(found) = entries
            .iter_mut()
            .find(|entry| entry.rule == rule && *entry.path == **path)
        {
            found.uses = found.uses.saturating_add(1);
        } else {
            entries.push(Shared {
                path: Arc::clone(path),
                rule,
                uses: 1,
                key: None,
            });
        }
    }

    fn assign_keys(&mut self) {
        let first = self.root.first_key;
        let last = first.saturating_add(self.root.most_resources);
        let mut next = first;
        let mut buckets: Vec<(&u64, &mut Vec<Shared>)> = self.shared.iter_mut().collect();
        // A total order, so that the same list writes the same bytes: the map's own order is
        // seeded afresh for every map, and two outlines of one length used to fall in it
        // (ADR 4510). The digest is `DefaultHasher::new`'s, whose keys are fixed.
        buckets.sort_by_key(|(digest, bucket)| {
            (
                bucket.first().map(|entry| entry.path.commands().len()),
                **digest,
            )
        });
        for (_, bucket) in buckets {
            for entry in bucket.iter_mut() {
                if entry.uses > 1 && next < last {
                    entry.key = Some(next);
                    next = next.saturating_add(1);
                }
            }
        }
    }

    fn write_resources(&mut self) {
        let mut keyed: Vec<(usize, String)> = self
            .shared
            .values()
            .flatten()
            .filter_map(|entry| {
                entry.key.map(|key| {
                    (
                        key,
                        format!(
                            "<PathGeometry x:Key=\"P{key}\" FillRule=\"{}\" Figures=\"{}\"/>",
                            fill_rule_name(entry.rule),
                            path_data(&entry.path, None)
                        ),
                    )
                })
            })
            .collect();
        if keyed.is_empty() {
            return;
        }
        keyed.sort_by_key(|(key, _)| *key);
        for (_, markup) in &keyed {
            self.resources.push_str(markup);
        }
        self.keys = keyed.len();
        // The dictionary's own two elements, counted by each page on the sheet as a page of its
        // own counts them.
        self.elements = self.elements.saturating_add(keyed.len().saturating_add(2));
    }

    /// The `Data` of a path: its resource where it has one, else the geometry inline.
    fn data(&self, path: &Arc<Path>, rule: FillRule, inline_rule: Option<FillRule>) -> String {
        let key = self.shared.get(&digest(path)).and_then(|bucket| {
            bucket
                .iter()
                .find(|entry| entry.rule == rule && *entry.path == **path)
                .and_then(|entry| entry.key)
        });
        match key {
            Some(key) => format!("{{StaticResource P{key}}}"),
            None => path_data(path, inline_rule),
        }
    }

    /// The `Data` of each `<Path>` a fill is written as: its geometry, or where a subpath
    /// collapses under the job's pixels, the subpaths that enclose an area under the command's
    /// rule and §10.7.4's marks under the non-zero rule (`figures::filled`, ADR 4781). Each beyond
    /// the first is counted as an element here.
    fn fill_data(&mut self, path: &Arc<Path>, transform: Transform, rule: FillRule) -> Vec<String> {
        let Some(split) = figures::filled(path, transform.then(self.target.transform)) else {
            return vec![self.data(path, rule, Some(rule))];
        };
        let data: Vec<String> = [(&split.filled, rule), (&split.marks, FillRule::NonZero)]
            .into_iter()
            .filter(|(figures, _)| !figures.is_empty())
            .map(|(figures, rule)| path_data(figures, Some(rule)))
            .collect();
        self.elements = self.elements.saturating_add(data.len().saturating_sub(1));
        data
    }

    /// Writes one command inside the clip canvases `stack` holds open in the current scope.
    fn command(&mut self, command: &Command, stack: &mut Vec<Link>) -> Result<(), WriteError> {
        let clip = classify::blit_clip(self.list, self.target.transform, command);
        let chain = classify::links_within(self.list, self.target.transform, clip, self.floor)
            .ok_or(WriteError::Inconsistent(self.index))?;
        if self.admits_nothing(clip) {
            // Nothing passes an empty clip, so nothing is written for it.
            return Ok(());
        }
        if self.in_brush == 0
            && let Command::Stroke { path, .. } = command
            && let Some(stroked) = self.table.stroked_glyph_of(path)
        {
            return self.stroked_glyph(command, stroked, clip, (stack, &chain));
        }
        // A glyph inside a tiled glyph's cell is painted once a copy and a tile, so it is not text
        // the page states once; it stays a path.
        let glyph = if self.in_brush > 0 {
            None
        } else {
            self.table.glyph_of(command, false)
        };
        if let Some(glyph) = glyph.as_ref()
            && stack.as_slice() == chain.as_slice()
            && self.run.is_some()
            && let Some((fill, alpha, colour)) = self.run_fill(command)
        {
            let scale = f64::from(self.target.transform.max_stretch());
            if let Some(run) = self.run.as_mut()
                && run
                    .extend(glyph.clone(), command, (&fill, alpha), scale)
                    .is_ok()
            {
                self.table.carried(glyph.stroke());
                self.note_colour(colour);
                if fill == RunFill::Trace {
                    self.element(command)?;
                }
                return Ok(());
            }
        }
        self.flush_run();
        let shared = stack
            .iter()
            .zip(&chain)
            .take_while(|(open, wanted)| open == wanted)
            .count();
        self.close_clips(stack, shared);
        for link in chain.iter().skip(shared) {
            self.open_clip(link.written)?;
            stack.push(*link);
        }
        if let Some(glyph) = glyph
            && let Command::Fill { transform, .. } = command
            && runs::run_space(*transform).is_some()
            && let Some((fill, alpha, colour)) = self.run_fill(command)
        {
            let painted_by_path = fill == RunFill::Trace;
            let stroke = glyph.stroke();
            if let Some(run) = Run::start(glyph, command, fill, alpha) {
                self.table.carried(stroke);
                self.note_colour(colour);
                self.run = Some(run);
                if painted_by_path {
                    self.element(command)?;
                }
                return Ok(());
            }
        }
        if let Command::Group {
            commands,
            alpha,
            mask,
            ..
        } = command
        {
            let _ = write!(self.out, "<Canvas Opacity=\"{alpha}\">");
            self.elements = self.elements.saturating_add(1);
            if let Some(mask) = mask {
                self.mask(*mask, command)?;
            }
            let composes = *alpha < 1.0 || mask.is_some();
            self.composed = self.composed.saturating_add(usize::from(composes));
            self.scope(commands)?;
            self.composed = self.composed.saturating_sub(usize::from(composes));
            self.out.push_str("</Canvas>");
            return Ok(());
        }
        if let Command::Shaped { object, .. } = command {
            return self.command(object, stack);
        }
        self.painted(command)
    }

    /// One painting command's element, inside a canvas whose `OpacityMask` is its soft mask where
    /// it has one.
    fn painted(&mut self, command: &Command) -> Result<(), WriteError> {
        let masked = command.mask();
        if let Some(mask) = masked {
            self.out.push_str("<Canvas>");
            self.elements = self.elements.saturating_add(1);
            self.mask(mask, command)?;
        }
        self.element(command)?;
        if masked.is_some() {
            self.out.push_str("</Canvas>");
        }
        Ok(())
    }

    /// ADR 5061: a glyph's stroke (§9.3.6's modes 1, 2, 5 and 6, where no run took its fill) as the
    /// path it is, beside a trace run that states the glyph's text where its outline lies, as a
    /// shaded glyph's run does (ADR 4898): black at an opacity no eight-bit pixel shows, so the
    /// stroke is drawn as it was and the page keeps its text.
    fn stroked_glyph(
        &mut self,
        command: &Command,
        stroked: runs::StrokedGlyph,
        clip: Option<ClipId>,
        (stack, chain): (&mut Vec<Link>, &[Link]),
    ) -> Result<(), WriteError> {
        self.trace_beside(stroked, clip, (stack, chain))?;
        self.painted(command)
    }

    /// A stroked glyph's trace run inside `clip`, whose chain is `chain`: joined to the run being
    /// gathered where [`Self::command`] would join a fill's, or begun.
    fn trace_beside(
        &mut self,
        stroked: runs::StrokedGlyph,
        clip: Option<ClipId>,
        (stack, chain): (&mut Vec<Link>, &[Link]),
    ) -> Result<(), WriteError> {
        let fill = stroked.fill(clip);
        let scale = f64::from(self.target.transform.max_stretch());
        let glyph = if stack.as_slice() == chain
            && let Some(run) = self.run.as_mut()
        {
            match run.extend(stroked.glyph, &fill, (&RunFill::Trace, 1.0), scale) {
                Ok(()) => return Ok(()),
                Err(glyph) => glyph,
            }
        } else {
            stroked.glyph
        };
        self.flush_run();
        self.open_chain(stack, chain)?;
        if runs::run_space(stroked.transform).is_some() {
            self.run = Run::start(glyph, &fill, RunFill::Trace, 1.0);
        }
        Ok(())
    }

    /// ADR 5061: the stroked glyphs whose text nothing stated beside their fill or their stroke —
    /// a stroke inside a region the oracle draws, or one that kept its tiles — each a trace run at
    /// the end of the page inside the clip its stroke was drawn in, so that no text drawn as an
    /// outline leaves the page. A trace moves no eight-bit pixel (ADR 4898), so where it lies in
    /// the page's order is no part of what the page shows.
    fn strokes_left(&mut self, stack: &mut Vec<Link>) -> Result<(), WriteError> {
        let left = self.table.strokes_left();
        if left.is_empty() {
            return Ok(());
        }
        let mut clips = HashMap::new();
        stroke_clips(self.list.commands(), &mut clips);
        for tiled in &self.table.tiled {
            if let TiledPart::Stroke { .. } = tiled.part {
                clips.insert(runs::stroke_key(&tiled.outline), tiled.tiling.region_clip);
            }
        }
        for (key, stroked) in left {
            let clip = clips.get(&key).copied().flatten();
            // A clip whose chain the page cannot state leaves the trace at the page's own level:
            // the text is kept, and the trace moves no pixel wherever it lies.
            let (clip, chain) = match classify::links(self.list, self.target.transform, clip) {
                Some(chain) => (clip, chain),
                None => (None, Vec::new()),
            };
            self.trace_beside(stroked, clip, (stack, &chain))?;
        }
        Ok(())
    }

    /// Commands in a scope of their own: a group's elements, or a mask's.
    fn scope(&mut self, commands: &[Command]) -> Result<(), WriteError> {
        let mut stack = Vec::new();
        for command in commands {
            self.command(command, &mut stack)?;
        }
        self.close_clips(&mut stack, 0);
        Ok(())
    }

    /// The side tables' tiled regions this page writes as brushes, by the first command of their
    /// tiles: the last of those commands and the region's place in the table; and why each glyph
    /// under section 18.7.1's bound keeps its tiles (ADRs 4981, 4982, 5031). A path under the bound
    /// keeps its tiles unsaid, since no text rides on it and the tiles are the oracle's drawing.
    ///
    /// A region is taken only where what the interpretation recorded is what the list holds: its
    /// commands, the tiles and nothing else, all inside the clip it names, none masked, and its cell's
    /// commands as many canvases deep as section 18.2 allows inside a brush, none of them a region.
    /// Anything else keeps the tiles, which are still the oracle's drawing.
    fn tiled_plan(&self) -> (BTreeMap<usize, (usize, usize)>, Vec<GlyphAsPath>) {
        let context = classify::Context {
            list: self.list,
            target: self.target,
        };
        let mut taken = BTreeMap::new();
        let mut kept = Vec::new();
        let mut free_from = 0_usize;
        for (place, tiled) in self.table.tiled.iter().enumerate() {
            // ADR 5062: a path's tiling keeps its tiles unless a person asked for its brush.
            if !tiled.glyph && !self.tiled_paths_as_brushes {
                continue;
            }
            let mark = &tiled.tiling;
            let region = mark.region_clip;
            let Some(tiles) = self.list.commands().get(mark.commands.clone()) else {
                continue;
            };
            let tiles_held = match &tiled.part {
                TiledPart::Fill(_) => {
                    region.is_some()
                        && tiles.iter().all(|command| {
                            command.mask().is_none()
                                && classify::within_clip(self.list, command, region)
                        })
                }
                TiledPart::Stroke { stroke, shape } => {
                    self.shaped_by_the_stroke(tiled, tiles, (stroke, *shape))
                        && self.one_stroke_element(tiled, stroke, &context)
                }
            };
            let well_formed = !tiles.is_empty()
                && mark.commands.start >= free_from
                && tiles_held
                && mark.cell.iter().all(|command| {
                    tile_command(command, |inner| {
                        inner.mask().is_none()
                            && classify::within_clip(self.list, inner, region)
                            && classify::links_within(
                                self.list,
                                self.target.transform,
                                inner.clip(),
                                region,
                            )
                            .is_some()
                    }) && context.fallback(command, BRUSH_CANVASES).is_none()
                });
            if !well_formed {
                continue;
            }
            match tiles::brush(tiled, self.target.transform) {
                Ok(_) => {
                    free_from = mark.commands.end;
                    if !self.tiles_given_up {
                        taken.insert(
                            mark.commands.start,
                            (mark.commands.end.saturating_sub(1), place),
                        );
                    }
                }
                Err(Kept::UnderTheBound) if tiled.glyph => {
                    kept.push(GlyphAsPath::TileUnderTheBound);
                }
                Err(Kept::UnderTheBound | Kept::NotABrush) => {}
            }
        }
        (taken, kept)
    }

    /// ADR 5045: whether a tiled stroke's `expanded` commands are what the interpretation draws for one — a
    /// single isolated group, at full alpha and under the `Normal` mode, shaped by the alpha mask
    /// `shape` whose one command strokes the region's own outline with `stroke` in opaque white,
    /// and whose elements are unmasked and inside the clip the record names. That group is §11.5.2's
    /// shape of the stroke applied to the tiles, which is what a stroke's brush paints.
    fn shaped_by_the_stroke(
        &self,
        tiled: &TiledRegion,
        expanded: &[Command],
        (stroke, shape): (&Stroke, SoftMaskId),
    ) -> bool {
        let [
            Command::Group {
                commands,
                alpha,
                clip: None,
                mask: Some(mask),
                blend: pdf_render::BlendMode::Normal,
                isolated: true,
                knockout: false,
                blending: None,
                ..
            },
        ] = expanded
        else {
            return false;
        };
        let Some(shaping) = self.list.soft_mask(shape) else {
            return false;
        };
        let stroked = matches!(
            shaping.commands.as_slice(),
            [Command::Stroke {
                path,
                transform,
                stroke: drawn,
                paint: Paint::Solid(pdf_render::Color::WHITE),
                clip: None,
                mask: None,
                blend: pdf_render::BlendMode::Normal,
            }] if Arc::ptr_eq(path, &tiled.outline)
                && *transform == tiled.transform
                && drawn == stroke
        );
        *mask == shape
            // A group's alpha is at most 1.0, so this is the full alpha the interpreter states.
            && *alpha >= 1.0
            && classify::states_as_alpha(shaping)
            && stroked
            && commands.iter().all(|command| {
                command.mask().is_none()
                    && classify::within_clip(self.list, command, tiled.tiling.region_clip)
            })
    }

    /// ADR 5045: whether a tiled stroke is one element the writer states exactly: the stroke a
    /// solid colour would be written as is markup, and is one `<Path>` — a stroke whose §8.5.3.2
    /// circles are elements of their own would paint the brush twice where they meet the rest.
    /// A mixed mitre (ADR 4894's outline filled) is not taken: the outline's region under a tiled
    /// brush read back past the placed bound where the solid outline reads back within it.
    fn one_stroke_element(
        &self,
        tiled: &TiledRegion,
        stroke: &Stroke,
        context: &classify::Context<'_>,
    ) -> bool {
        let solid = Command::Stroke {
            path: Arc::clone(&tiled.outline),
            transform: tiled.transform,
            stroke: stroke.clone(),
            paint: Paint::Solid(pdf_render::Color::BLACK),
            clip: tiled.tiling.region_clip,
            mask: None,
            blend: pdf_render::BlendMode::Normal,
        };
        if context.fallback(&solid, 0).is_some() {
            return false;
        }
        let Some(pen) = classify::pen(
            &tiled.outline,
            tiled.transform,
            self.target.transform,
            stroke,
        ) else {
            return false;
        };
        // A stroke of mixed mitres is its outline, one mask over the brush (ADR 5095).
        classify::mitre(&pen.path, &pen.stroke) == Mitre::Mixed
            || figures::stroked(&pen.path, pen.stroke.cap, pen.stroke.width)
                .is_none_or(|written| written.dots.is_empty() || written.figures.is_empty())
    }

    /// A tiled region: its outline filled with the brush of its tiling (ECMA-388 sections 13.3 and
    /// 13.4), and a glyph's text in a run, as a shaded glyph's is (ADRs 4877, 4898, 4981, 5031). The
    /// run joins the line's other glyphs where [`Self::command`] would join them.
    fn tiled_region(&mut self, place: usize, stack: &mut Vec<Link>) -> Result<(), WriteError> {
        let index = self.index;
        let inconsistent = || WriteError::Inconsistent(index);
        let tiled = self
            .table
            .tiled
            .get(place)
            .cloned()
            .ok_or_else(inconsistent)?;
        // The table took this region only where `brush` accepted it at this transform, so a
        // refusal here is the table and the writer disagreeing, which is what `Inconsistent` names.
        let brush = tiles::brush(&tiled, self.target.transform).map_err(|_| inconsistent())?;
        // A fill's tiles are inside the region's clip, which the element's geometry states; a
        // stroke's are inside the clip in force, which its element is written inside.
        let outside = match &tiled.part {
            TiledPart::Fill(_) => {
                self.list
                    .clip(tiled.tiling.region_clip.ok_or_else(inconsistent)?)
                    .ok_or_else(inconsistent)?
                    .parent
            }
            TiledPart::Stroke { .. } => tiled.tiling.region_clip,
        };
        let chain =
            classify::links(self.list, self.target.transform, outside).ok_or_else(inconsistent)?;
        // The fill no command makes, stated so that a run measures it as it measures any glyph's.
        let fill = Command::Fill {
            path: Arc::clone(&tiled.outline),
            transform: tiled.transform,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(pdf_render::Color::BLACK),
            clip: outside,
            mask: None,
            blend: pdf_render::BlendMode::Normal,
        };
        if let TiledPart::Stroke { stroke, .. } = &tiled.part {
            // ADR 5061: a glyph's stroke states the glyph's text beside it, as an untiled one's.
            if let Some(stroked) = self.table.stroked_glyph_of(&tiled.outline) {
                self.trace_beside(stroked, outside, (stack, &chain))?;
            } else {
                self.flush_run();
                self.open_chain(stack, &chain)?;
            }
            return self.tiled_stroke(&tiled, stroke);
        }
        if !tiled.glyph {
            self.flush_run();
            self.open_chain(stack, &chain)?;
            return self.tiled_element(&tiled, &brush);
        }
        let glyph = self.table.tiled_glyph_of(&tiled);
        let stroke = glyph.as_ref().and_then(GlyphUse::stroke);
        if self.tiled_brush_in_runs
            && let Some(glyph) = glyph.clone()
            && let Some(run) = Run::start(glyph, &fill, RunFill::Brush, 1.0)
            && let Some(space) = run.space()
            && let Some(into_run) = tiles::invert_wide(space)
        {
            self.table.carried(stroke);
            self.flush_run();
            self.open_chain(stack, &chain)?;
            let in_run = tiles::Brush {
                transform: tiles::then_wide(tiled.tiling.matrix, into_run),
                ..brush
            };
            return self.tiled_run(&tiled, &run, &in_run);
        }
        let scale = f64::from(self.target.transform.max_stretch());
        if let Some(glyph) = glyph.as_ref()
            && stack.as_slice() == chain.as_slice()
            && let Some(run) = self.run.as_mut()
            && run
                .extend(glyph.clone(), &fill, (&RunFill::Trace, 1.0), scale)
                .is_ok()
        {
            self.table.carried(stroke);
            return self.tiled_element(&tiled, &brush);
        }
        self.flush_run();
        self.open_chain(stack, &chain)?;
        if let Some(glyph) = glyph
            && runs::run_space(tiled.transform).is_some()
        {
            self.run = Run::start(glyph, &fill, RunFill::Trace, 1.0);
            self.table.carried(stroke.filter(|_| self.run.is_some()));
        }
        self.tiled_element(&tiled, &brush)
    }

    /// Closes the clips of `stack` past what it shares with `chain` and opens the rest of `chain`.
    fn open_chain(&mut self, stack: &mut Vec<Link>, chain: &[Link]) -> Result<(), WriteError> {
        let shared = stack
            .iter()
            .zip(chain)
            .take_while(|(open, wanted)| open == wanted)
            .count();
        self.close_clips(stack, shared);
        for link in chain.iter().skip(shared) {
            self.open_clip(link.written)?;
            stack.push(*link);
        }
        Ok(())
    }

    /// The `<Path>` of a tiled region's outline filled with its `VisualBrush` (ADR 4837's points 1
    /// to 4), under the region's own fill rule.
    fn tiled_element(
        &mut self,
        tiled: &TiledRegion,
        brush: &tiles::Brush,
    ) -> Result<(), WriteError> {
        let rule = match tiled.part {
            TiledPart::Fill(rule) => rule,
            TiledPart::Stroke { .. } => return Err(WriteError::Inconsistent(self.index)),
        };
        let data = self.data(&tiled.outline, rule, Some(rule));
        let _ = write!(self.out, "<Path Data=\"{data}\"");
        self.opacity_and_transform(1.0, tiled.transform);
        self.out.push_str("><Path.Fill>");
        // The path.
        self.elements = self.elements.saturating_add(1);
        let written = self.visual_brush(tiled, brush);
        self.out.push_str("</Path.Fill></Path>");
        written
    }

    /// ADR 5045: a tiled stroke as the `<Path>` its solid stroke would be (ADRs 4782, 4783, 4893),
    /// with the tiling's `VisualBrush` in `Path.Stroke` — ECMA-388 section 11.1.3: "a brush, which
    /// is used to fill the borders according to the stroke properties" — or, where the stroke is
    /// its circles alone, in `Path.Fill`. The brush is placed in the
    /// space the element is written in, which for the thinnest line is the device's.
    fn tiled_stroke(&mut self, tiled: &TiledRegion, stroke: &Stroke) -> Result<(), WriteError> {
        let inconsistent = || WriteError::Inconsistent(self.index);
        let pen = classify::pen(
            &tiled.outline,
            tiled.transform,
            self.target.transform,
            stroke,
        )
        .ok_or_else(inconsistent)?;
        let (pen_path, transform, stroke) = (pen.path.as_ref(), pen.transform, pen.stroke.as_ref());
        let in_pen_space = TiledRegion {
            transform,
            ..tiled.clone()
        };
        // As a fill's: the table accepted this region's brush, and the pen's space places the same
        // copies, so a refusal is the table and the writer disagreeing.
        let brush =
            tiles::brush(&in_pen_space, self.target.transform).map_err(|_| inconsistent())?;
        if classify::mitre(pen_path, stroke) == Mitre::Mixed {
            return self.masked_tiled_stroke(&in_pen_space, &brush, (pen_path, stroke));
        }
        let (data, filled) = match figures::stroked(pen_path, stroke.cap, stroke.width) {
            None => (path_data(pen_path, None), false),
            Some(written) if !written.figures.is_empty() => {
                (path_data(&written.figures, None), false)
            }
            Some(written) => (path_data(&written.dots, Some(FillRule::NonZero)), true),
        };
        let _ = write!(self.out, "<Path Data=\"{data}\"");
        if !filled {
            let join = match (stroke.join, classify::mitre(pen_path, stroke)) {
                (LineJoin::Miter, Mitre::Bevelled | Mitre::Mixed) | (LineJoin::Bevel, _) => "Bevel",
                (LineJoin::Miter, Mitre::Kept) => "Miter",
                (LineJoin::Round, _) => "Round",
            };
            self.pen(stroke, join);
        }
        self.opacity_and_transform(1.0, transform);
        let property = if filled { "Path.Fill" } else { "Path.Stroke" };
        let _ = write!(self.out, "><{property}>");
        // The path.
        self.elements = self.elements.saturating_add(1);
        let written = self.visual_brush(&in_pen_space, &brush);
        let _ = write!(self.out, "</{property}></Path>");
        written
    }

    /// ADR 5095: a tiled stroke whose mitres §8.4.3.5's limit keeps at one join and bevels at
    /// another, as a `<Canvas>` whose `OpacityMask` is the stroke's outline (ADR 4894's, filled
    /// under the non-zero rule) and whose content is a `<Path>` past the outline's device bounds
    /// filled with the tiling's brush (ECMA-388 sections 13.8 and 18.7).
    ///
    /// The interpretation draws a tiled stroke as its tiles in one group shaped by the stroke's
    /// mask (§11.5.2, ADR 0735), so a pixel of the outline's coverage `k` under two tiles of
    /// coverage `a` and `b` is `k·(1 − (1 − a)(1 − b))`. Section 13.8's mask multiplies the
    /// canvas's composed content by the alpha of the outline at that pixel, `k`, and the content
    /// is the tiles composed by the brush over a path that covers the pixel whole: the same
    /// product, where the outline filled with the brush is a fill the reader cuts each tile of
    /// (ADR 5064).
    fn masked_tiled_stroke(
        &mut self,
        tiled: &TiledRegion,
        brush: &tiles::Brush,
        (pen_path, stroke): (&Path, &Stroke),
    ) -> Result<(), WriteError> {
        let inconsistent = || WriteError::Inconsistent(self.index);
        let transform = tiled.transform;
        let to_device = transform.then(self.target.transform);
        let outline =
            figures::mitred_outline(pen_path, stroke, to_device).ok_or_else(inconsistent)?;
        // The cover reaches two device pixels past the outline on every side, so no pixel the
        // outline touches is a partial pixel of the cover: its coverage there is one, and the
        // mask's `k` is the only edge.
        let bounds = outline.bounds(to_device).ok_or_else(inconsistent)?;
        let from_device = tiles::invert_wide(to_device).ok_or_else(inconsistent)?;
        let (x0, y0) = (bounds.min.x - COVER_MARGIN, bounds.min.y - COVER_MARGIN);
        let (x1, y1) = (bounds.max.x + COVER_MARGIN, bounds.max.y + COVER_MARGIN);
        let mut cover = Path::new();
        cover.push(PathCommand::MoveTo(from_device.apply(Point::new(x0, y0))));
        for corner in [(x1, y0), (x1, y1), (x0, y1)] {
            cover.push(PathCommand::LineTo(
                from_device.apply(Point::new(corner.0, corner.1)),
            ));
        }
        cover.push(PathCommand::Close);
        let size = self.list.page_size;
        let box_ = format!("0,0,{},{}", size.width, size.height);
        let _ = write!(
            self.out,
            "<Canvas><Canvas.OpacityMask><VisualBrush Viewbox=\"{box_}\" ViewboxUnits=\"Absolute\" \
             Viewport=\"{box_}\" ViewportUnits=\"Absolute\" TileMode=\"None\"><VisualBrush.Visual>\
             <Canvas><Path Data=\"{}\" Fill=\"#FF000000\"",
            path_data(&outline, Some(FillRule::NonZero))
        );
        self.opacity_and_transform(1.0, transform);
        let _ = write!(
            self.out,
            "/></Canvas></VisualBrush.Visual></VisualBrush></Canvas.OpacityMask><Path Data=\"{}\"",
            path_data(&cover, None)
        );
        self.opacity_and_transform(1.0, transform);
        self.out.push_str("><Path.Fill>");
        // The canvas, the mask's brush, its visual's canvas, the outline, and the cover.
        self.elements = self.elements.saturating_add(5);
        let written = self.visual_brush(tiled, brush);
        self.out.push_str("</Path.Fill></Path></Canvas>");
        written
    }

    /// ADR 5030's probe: a tiled glyph as a `<Glyphs>` run of its own, `run`, whose `Fill` is the
    /// tiling's `VisualBrush` stated in the run's space, with no `<Path>` and no trace beside it.
    fn tiled_run(
        &mut self,
        tiled: &TiledRegion,
        run: &Run,
        brush: &tiles::Brush,
    ) -> Result<(), WriteError> {
        // The run's font is an index `runs::collect` gave out of this same list.
        let Some((part, _)) = self.font_parts.get(run.font()) else {
            return Err(WriteError::Inconsistent(self.index));
        };
        let reference = names::reference(&self.part_name(), part);
        let open = run.markup(&reference);
        let open = open.strip_suffix("/>").unwrap_or(&open);
        let _ = write!(self.out, "{open}><Glyphs.Fill>");
        self.elements = self.elements.saturating_add(1);
        self.in_runs = self.in_runs.saturating_add(run.len());
        self.fonts.insert(run.font());
        let written = self.visual_brush(tiled, brush);
        self.out.push_str("</Glyphs.Fill></Glyphs>");
        written
    }

    /// A tiled region's `VisualBrush`: `Viewbox` = `Viewport` = the cell, `TileMode="Tile"`, and a
    /// `Visual` holding each copy of the cell's commands that reaches the tile, each under its own
    /// `/BBox` clip (`tiles`, ADR 4837's points 1 to 4).
    fn visual_brush(
        &mut self,
        tiled: &TiledRegion,
        brush: &tiles::Brush,
    ) -> Result<(), WriteError> {
        let [x, y, width, height] = brush.viewbox;
        let viewbox = format!("{x},{y},{width},{height}");
        let _ = write!(
            self.out,
            "<VisualBrush Viewbox=\"{viewbox}\" ViewboxUnits=\"Absolute\" \
             Viewport=\"{viewbox}\" ViewportUnits=\"Absolute\" TileMode=\"Tile\" \
             Transform=\"{}\"><VisualBrush.Visual><Canvas>",
            matrix(brush.transform)
        );
        // The brush, the visual and its canvas.
        self.elements = self.elements.saturating_add(3);
        // The run being gathered belongs outside the brush, and the brush's commands are composed
        // by the tile before they reach the page (section 18.7.4).
        let run = self.run.take();
        let floor = std::mem::replace(&mut self.floor, tiled.tiling.region_clip);
        self.composed = self.composed.saturating_add(1);
        self.in_brush = self.in_brush.saturating_add(1);
        let mut written = Ok(());
        for copy in &brush.copies {
            let _ = write!(self.out, "<Canvas RenderTransform=\"{}\">", matrix(*copy));
            self.elements = self.elements.saturating_add(1);
            written = self.scope(&tiled.tiling.cell);
            self.out.push_str("</Canvas>");
            if written.is_err() {
                break;
            }
        }
        self.composed = self.composed.saturating_sub(1);
        self.in_brush = self.in_brush.saturating_sub(1);
        self.floor = floor;
        self.run = run;
        self.out
            .push_str("</Canvas></VisualBrush.Visual></VisualBrush>");
        written
    }

    /// The part name of the page being written, which its markup's references are relative to.
    fn part_name(&self) -> String {
        names::page(self.index.saturating_add(1))
    }

    /// Writes the run being gathered, if any, as a `<Glyphs>` element.
    fn flush_run(&mut self) {
        let Some(run) = self.run.take() else {
            return;
        };
        // The run's font is an index `runs::collect` gave out of this same list, so it is
        // always there.
        let Some((part, _)) = self.font_parts.get(run.font()) else {
            return;
        };
        let reference = names::reference(&self.part_name(), part);
        self.out.push_str(&run.markup(&reference));
        self.elements = self.elements.saturating_add(1);
        self.in_runs = self.in_runs.saturating_add(run.len());
        self.fonts.insert(run.font());
    }

    /// Whether the chain ending at `clip` admits no point: one of its clips is empty.
    fn admits_nothing(&self, clip: Option<ClipId>) -> bool {
        let mut at = clip;
        while let Some(id) = at {
            let Some(link) = self.list.clip(id) else {
                return false;
            };
            if link.admits_nothing() {
                return true;
            }
            at = link.parent;
        }
        false
    }

    fn open_clip(&mut self, id: ClipId) -> Result<(), WriteError> {
        let clip = self
            .list
            .clip(id)
            .ok_or(WriteError::Inconsistent(self.index))?;
        // ADR 5083: the clip's figures are written in the canvas's own space, its transform
        // already applied, since Microsoft Print to PDF drops a clip geometry's `Transform`.
        let mut placed = Path::new();
        placed.extend_transformed(&clip.path, clip.transform);
        let _ = write!(
            self.out,
            "<Canvas><Canvas.Clip><PathGeometry FillRule=\"{}\" Figures=\"{}\"/></Canvas.Clip>",
            fill_rule_name(clip.fill_rule),
            path_data(&placed, None)
        );
        self.elements = self.elements.saturating_add(3);
        Ok(())
    }

    fn close_clips(&mut self, stack: &mut Vec<Link>, keep: usize) {
        self.flush_run();
        while stack.len() > keep {
            stack.pop();
            self.out.push_str("</Canvas>");
        }
    }

    /// A soft mask as the enclosing canvas's `OpacityMask`. An alpha mask is a visual brush of its
    /// commands, mapped one to one onto the page (sections 13.4.1, 13.8); any other is
    /// [`Self::raster_mask`] over `masked`'s device extent.
    fn mask(&mut self, id: SoftMaskId, masked: &Command) -> Result<(), WriteError> {
        let mask = self
            .list
            .soft_mask(id)
            .ok_or(WriteError::Inconsistent(self.index))?;
        if !classify::states_as_alpha(mask) {
            return self.raster_mask(id, self.device_bounds(masked));
        }
        let commands = mask.commands.clone();
        self.open_mask_visual();
        self.composed = self.composed.saturating_add(1);
        self.scope(&commands)?;
        self.composed = self.composed.saturating_sub(1);
        self.close_mask_visual();
        Ok(())
    }

    /// A soft mask ECMA-388 cannot state — a luminosity mask, or one with a transfer function —
    /// as an `ImageBrush` of the oracle's mask values at the job's pixels over `pixels` (ADR 4927).
    ///
    /// Section 13.8 reads only an opacity mask's alpha channel, and nothing in ECMA-388 turns a
    /// colour into one (ADR 4896), so the values are the oracle's: one opaque black rectangle over
    /// `pixels`, under mask `id`, drawn on the white page the oracle draws on (§11.4.7). Where the
    /// mask's value is `m`, the oracle paints `(1 − m)·255` there, so the brush's alpha is `255 − v`
    /// for the value `v` it drew, black, one image pixel per job pixel. The brush covers `pixels`,
    /// a pixel wider than the masked content's extent each side, and is transparent past it,
    /// where the content has no ink.
    ///
    /// Its viewport is the unit square, onto the device rectangle (its first row at the top) and
    /// from there into the list's space, so a rotated or scaled job places it on the pixels it was
    /// drawn for.
    ///
    /// Past [`Options::band_pixels`] it is bands, as a region is ([`Self::banded_mask`]).
    fn raster_mask(&mut self, id: SoftMaskId, pixels: [u32; 4]) -> Result<(), WriteError> {
        let [x0, y0, x1, y1] = pixels;
        let width = x1.saturating_sub(x0).max(1);
        let height = y1.saturating_sub(y0).max(1);
        let to_list = self
            .target
            .transform
            .invert()
            .ok_or(WriteError::Inconsistent(self.index))?;
        let mut rectangle = Path::new();
        let (left, top) = (float(x0), float(y0));
        let (right, bottom) = (left + float(width), top + float(height));
        rectangle.push(PathCommand::MoveTo(Point::new(left, top)));
        rectangle.push(PathCommand::LineTo(Point::new(right, top)));
        rectangle.push(PathCommand::LineTo(Point::new(right, bottom)));
        rectangle.push(PathCommand::LineTo(Point::new(left, bottom)));
        rectangle.push(PathCommand::Close);
        let mut list = self
            .regions
            .tables
            .take()
            .unwrap_or_else(|| no_commands(self.list));
        list.push(Command::Fill {
            path: Arc::new(rectangle),
            transform: to_list,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(pdf_render::Color::BLACK),
            clip: None,
            mask: Some(id),
            blend: pdf_render::BlendMode::Normal,
        });
        let rows = band_rows(width, height, self.band_pixels);
        if rows < height {
            let banded = self.banded_mask(&list, [x0, y0, x1, y1], rows, to_list);
            list.split_off_commands(0);
            self.regions.tables = Some(list);
            return banded;
        }
        let target = TargetSpec {
            width,
            height,
            transform: self
                .target
                .transform
                .then(Transform::translate(-left, -top)),
        };
        let raster = render_cpu::CpuRasterizer::new()
            .rasterize(&list, target)
            .map_err(|error| self.raster_error(&error))?;
        list.split_off_commands(0);
        self.regions.tables = Some(list);
        let png = mask_png(&raster)?;
        let name = self.image_parts.name_for(png, ImagePart::Png);
        let reference = names::reference(&self.part_name(), &format!("/{name}"));
        let placement =
            Transform::new(float(width), 0.0, 0.0, float(height), left, top).then(to_list);
        let _ = write!(
            self.out,
            "<Canvas.OpacityMask><ImageBrush ImageSource=\"{reference}\" \
             Viewbox=\"0,0,{width},{height}\" ViewboxUnits=\"Absolute\" Viewport=\"0,0,1,1\" \
             ViewportUnits=\"Absolute\" TileMode=\"None\" Transform=\"{}\"/></Canvas.OpacityMask>",
            matrix(placement)
        );
        self.elements = self.elements.saturating_add(2);
        if !self.images.contains(&name) {
            self.images.push(name);
        }
        Ok(())
    }

    /// [`Self::raster_mask`] past the job's budget: a visual brush, mapped one to one onto the page
    /// as an alpha mask's is, of one image for each band of `rows` rows (ADRs 4999, 10047). `list`
    /// draws the mask's values. Each band is a window of the page's own grid and starts on the row
    /// the last one ends on, and one is held at a time.
    fn banded_mask(
        &mut self,
        list: &DisplayList,
        [x0, y0, x1, y1]: [u32; 4],
        rows: u32,
        to_list: Transform,
    ) -> Result<(), WriteError> {
        self.open_mask_visual();
        let width = x1.saturating_sub(x0);
        let mut top = y0;
        while top < y1 {
            let bottom = top.saturating_add(rows).min(y1);
            let window = render_cpu::Shown {
                left: x0,
                top,
                width,
                height: bottom.saturating_sub(top),
            };
            let raster = render_cpu::CpuRasterizer::new()
                .rasterize_window(list, self.target, window)
                .map_err(|error| self.raster_error(&error))?;
            self.place_png(mask_png(&raster)?, [x0, top, x1, bottom], to_list);
            top = bottom;
        }
        self.close_mask_visual();
        Ok(())
    }

    /// Opens an `OpacityMask` that is a visual brush over the whole page, at the page's own scale
    /// (sections 13.4.1, 13.8).
    fn open_mask_visual(&mut self) {
        let size = self.list.page_size;
        let box_ = format!("0,0,{},{}", size.width, size.height);
        let _ = write!(
            self.out,
            "<Canvas.OpacityMask><VisualBrush Viewbox=\"{box_}\" ViewboxUnits=\"Absolute\" \
             Viewport=\"{box_}\" ViewportUnits=\"Absolute\" TileMode=\"None\"><VisualBrush.Visual><Canvas>"
        );
        self.elements = self.elements.saturating_add(4);
    }

    /// Closes [`Self::open_mask_visual`]'s.
    fn close_mask_visual(&mut self) {
        self.out
            .push_str("</Canvas></VisualBrush.Visual></VisualBrush></Canvas.OpacityMask>");
    }

    /// A fill, a stroke or an image as a `<Path>`.
    fn element(&mut self, command: &Command) -> Result<(), WriteError> {
        self.elements = self.elements.saturating_add(1);
        match command {
            Command::Fill {
                path,
                transform,
                fill_rule,
                paint: Paint::Solid(color),
                ..
            } => {
                if path.commands().is_empty() {
                    return Ok(());
                }
                let figures = self.fill_data(path, *transform, *fill_rule);
                let object = self.open_object(figures.len(), color.a);
                let (fill, native) = self.paint_text(command, false);
                self.note_colour(native);
                for data in figures {
                    let _ = write!(self.out, "<Path Data=\"{data}\" Fill=\"{fill}\"");
                    self.opacity_and_transform(object.alpha, *transform);
                    self.out.push_str("/>");
                }
                self.close_object(object);
            }
            // §8.7.4.5.3 and §8.7.4.5.4 as gradient brushes (ADR 4509); the classification
            // admitted this one, so the brush exists.
            Command::Fill {
                path,
                transform,
                fill_rule,
                paint: Paint::Shading(shading),
                ..
            } => {
                if path.commands().is_empty() {
                    return Ok(());
                }
                // ADR 5094: under the page's affine transfer, the ramp's stops through the map.
                let mapped = match self.transfer {
                    Some(transfer) => Some(
                        transfer
                            .shading(shading)
                            .ok_or(WriteError::Inconsistent(self.index))?,
                    ),
                    None => None,
                };
                let shading = mapped.as_ref().unwrap_or(shading);
                let brush = super::markup::in_element_space(shading, *transform)
                    .ok_or(WriteError::Inconsistent(self.index))
                    .and_then(|placed| {
                        // The classification admitted this brush, so a refusal is the two
                        // disagreeing, which is what `Inconsistent` names.
                        super::gradient::brush(&placed, *transform, self.target.transform)
                            .map_err(|_| WriteError::Inconsistent(self.index))
                    })?;
                let figures = self.fill_data(path, *transform, *fill_rule);
                let object = self.open_object(figures.len(), brush.alpha);
                for data in figures {
                    let _ = write!(self.out, "<Path Data=\"{data}\"");
                    self.opacity_and_transform(object.alpha, *transform);
                    self.out.push_str("><Path.Fill>");
                    self.out.push_str(&brush.markup);
                    self.out.push_str("</Path.Fill></Path>");
                    self.elements = self.elements.saturating_add(brush.elements);
                }
                self.close_object(object);
            }
            Command::Stroke {
                path,
                transform,
                stroke,
                paint: Paint::Solid(color),
                ..
            } => {
                if path.commands().is_empty() {
                    return Ok(());
                }
                self.stroke_element(command, path, *transform, stroke, color.a)?;
            }
            Command::Image {
                image: ImageSource::Decoded(image),
                transform,
                alpha,
                ..
            } => self.image_element(image, *transform, *alpha)?,
            // The classification sent every other construct to a region.
            _ => return Err(WriteError::Inconsistent(self.index)),
        }
        Ok(())
    }

    /// A decoded image as an `ImageBrush` of its samples, of the oracle's reduction of them, or of
    /// its own codestream where the job asked for one passed through (ADRs 4471, 4493, 4571).
    fn image_element(
        &mut self,
        image: &Image,
        transform: Transform,
        alpha: f32,
    ) -> Result<(), WriteError> {
        // ADR 5094: under the page's affine transfer, the samples through the oracle's
        // tables, and no codestream passed through, since it holds the samples unmapped.
        let mapped = self.transfer.map(|transfer| transfer.image(image));
        let image = mapped.as_ref().unwrap_or(image);
        let placement = transform.then(self.target.transform);
        if classify::by_centres(image, placement) {
            self.png_for(ImageAsPng::ByCentres);
            return self.image_by_centres(image, transform, alpha);
        }
        // More samples than the job has pixels for are the oracle's reduction of them
        // first (ADR 4471): the samples the oracle filters, and no more than the printer
        // places.
        let reduced = image.area_averaged(placement);
        if reduced.is_some() {
            self.png_for(ImageAsPng::Reduced);
        } else if mapped.is_none() && self.verdicts.asked() {
            match self.verdicts.of(image, self.image_marks) {
                Ok(passed) => {
                    self.as_jpeg = self.as_jpeg.saturating_add(1);
                    self.jpeg_path(&passed, transform, alpha);
                    return Ok(());
                }
                Err(reason) => self.as_png.push(reason),
            }
        }
        // The list's own samples are keyed before they are encoded (ADR 4571); a
        // reduction is this placement's, and is found by its PNG's bytes (ADR 4511).
        // A mapped copy is this page's, so it is found by its PNG's bytes as a reduction is.
        let name = match (&reduced, &mapped) {
            (Some(reduced), _) => self.image_parts.name_for(encode(reduced)?, ImagePart::Png),
            (None, Some(mapped)) => self.image_parts.name_for(encode(mapped)?, ImagePart::Png),
            (None, None) => self.image_parts.png_of_samples(image)?,
        };
        let image = reduced.as_ref().unwrap_or(image);
        let viewbox = (f64::from(image.width), f64::from(image.height));
        self.image_path(name, viewbox, transform, alpha);
        Ok(())
    }

    /// A solid stroke as the `<Path>` elements `figures::stroked` makes of its pen (ADRs 4782,
    /// 4783, 4893), or, where its mitres are kept at some joins and bevelled at others, as its
    /// outline filled under the non-zero rule, one element as the stroke is one object (ADR 4894).
    fn stroke_element(
        &mut self,
        command: &Command,
        path: &Arc<Path>,
        transform: Transform,
        stroke: &Stroke,
        alpha: f32,
    ) -> Result<(), WriteError> {
        let pen = classify::pen(path, transform, self.target.transform, stroke)
            .ok_or(WriteError::Inconsistent(self.index))?;
        let (pen_path, transform, stroke) = (pen.path.as_ref(), pen.transform, pen.stroke.as_ref());
        let mitre = classify::mitre(pen_path, stroke);
        let written = (mitre != Mitre::Mixed)
            .then(|| figures::stroked(pen_path, stroke.cap, stroke.width))
            .flatten();
        let portions = written.as_ref().map_or(1, |written| {
            usize::from(!written.figures.is_empty())
                .saturating_add(usize::from(!written.dots.is_empty()))
        });
        let object = self.open_object(portions, alpha);
        let alpha = object.alpha;
        let (fill, native) = self.paint_text(command, false);
        self.note_colour(native);
        if mitre == Mitre::Mixed {
            let outline =
                figures::mitred_outline(pen_path, stroke, transform.then(self.target.transform))
                    .ok_or(WriteError::Inconsistent(self.index))?;
            let data = path_data(&outline, Some(FillRule::NonZero));
            let _ = write!(self.out, "<Path Data=\"{data}\" Fill=\"{fill}\"");
            self.opacity_and_transform(alpha, transform);
            self.out.push_str("/>");
            self.close_object(object);
            return Ok(());
        }
        let join = match (stroke.join, mitre) {
            (LineJoin::Miter, Mitre::Bevelled | Mitre::Mixed) | (LineJoin::Bevel, _) => "Bevel",
            (LineJoin::Miter, Mitre::Kept) => "Miter",
            (LineJoin::Round, _) => "Round",
        };
        let Some(written) = written else {
            let data = match &pen.path {
                Cow::Borrowed(_) => self.data(path, FillRule::EvenOdd, None),
                Cow::Owned(device) => path_data(device, None),
            };
            let _ = write!(self.out, "<Path Data=\"{data}\" Stroke=\"{fill}\"");
            self.pen(stroke, join);
            self.opacity_and_transform(alpha, transform);
            self.out.push_str("/>");
            self.close_object(object);
            return Ok(());
        };
        if !written.figures.is_empty() {
            let data = path_data(&written.figures, None);
            let _ = write!(self.out, "<Path Data=\"{data}\" Stroke=\"{fill}\"");
            self.pen(stroke, join);
            self.opacity_and_transform(alpha, transform);
            self.out.push_str("/>");
        }
        // §8.5.3.2's circles are the stroke's own marks, painted after the rest as the
        // oracle paints them.
        if !written.dots.is_empty() {
            let data = path_data(&written.dots, Some(FillRule::NonZero));
            let _ = write!(self.out, "<Path Data=\"{data}\" Fill=\"{fill}\"");
            self.opacity_and_transform(alpha, transform);
            self.out.push_str("/>");
            self.elements = self.elements.saturating_add(1);
        }
        self.close_object(object);
        Ok(())
    }

    /// Opens a canvas under `alpha` around the elements of one object where it is written as more
    /// than one and is translucent, so that the opacity meets the backdrop once.
    ///
    /// ISO 32000-2 §11.6.2: "\[p]ortions of an object shall not be composited with one another". A
    /// fill's area and its §10.7.4 marks, and a stroke's rest and its §8.5.3.2 dots, are portions
    /// of one object, and an `Opacity` on each would apply twice where they cross. ECMA-388 section
    /// 18.5 composes a canvas on a surface of its own first (ADR 9897).
    fn open_object(&mut self, portions: usize, alpha: f32) -> Object {
        let own_canvas = portions > 1 && alpha < 1.0;
        if own_canvas {
            let _ = write!(self.out, "<Canvas Opacity=\"{alpha}\">");
            self.elements = self.elements.saturating_add(1);
            self.composed = self.composed.saturating_add(1);
        }
        Object {
            own_canvas,
            alpha: if own_canvas { 1.0 } else { alpha },
        }
    }

    /// Closes the canvas [`Self::open_object`] opened, where it opened one.
    fn close_object(&mut self, object: Object) {
        if object.own_canvas {
            self.composed = self.composed.saturating_sub(1);
            self.out.push_str("</Canvas>");
        }
    }

    /// A solid command's colour as markup: section 15.2's `ContextColor` under the document's own
    /// profile where [`super::native`] finds it qualifies and the command is not the glyph of a
    /// run (`in_run`; ADR 4725) where the job did not ask for runs in it too
    /// ([`Options::context_colour_in_runs`]), else the oracle's sRGB. Beside it, what the job's
    /// report counts once the colour is written ([`PageWriter::note_colour`]).
    fn paint_text(
        &mut self,
        command: &Command,
        in_run: bool,
    ) -> (String, Option<Result<usize, ColourAsSrgb>>) {
        let srgb = match command {
            Command::Fill {
                paint: Paint::Solid(color),
                ..
            }
            | Command::Stroke {
                paint: Paint::Solid(color),
                ..
            } => {
                colour(
                    self.transfer
                        .map_or(*color, |transfer| transfer.apply(*color)),
                )
                .0
            }
            _ => String::new(),
        };
        // A colour taken through the page's transfer is the sRGB one the map gives; the profile
        // the mark was stated in would carry the colour the map was not applied to.
        if self.profile_parts.is_none() || self.transfer.is_some() {
            return (srgb, None);
        }
        let Some(found) = self.colours.of(command) else {
            return (srgb, None);
        };
        let page_name = self.part_name();
        let Some(parts) = self.profile_parts.as_deref_mut() else {
            return (srgb, None);
        };
        let verdict = found.and_then(|mark| {
            if self.composed > 0 {
                return Err(ColourAsSrgb::Composed);
            }
            if in_run && !self.context_colour_in_runs {
                return Err(ColourAsSrgb::GlyphRun);
            }
            let part = parts.part_of(mark)?;
            Ok((part, mark))
        });
        match verdict {
            Ok((part, mark)) => {
                let Some(name) = parts.name(part) else {
                    return (srgb, None);
                };
                if mark.output_intent {
                    self.device_profiles.insert(part);
                }
                let reference = names::reference(&page_name, name);
                (
                    native::context_colour(&reference, &mark.components),
                    Some(Ok(part)),
                )
            }
            Err(reason) => (srgb, Some(Err(reason))),
        }
    }

    /// How a glyph fill `command` is stated as the fill of a run: a solid colour as
    /// [`PageWriter::paint_text`] writes it, with what the report counts of it, and the run's
    /// `Opacity`; a shading as no fill at all, the glyph painted by the `<Path>` the classification
    /// admitted it as, with its brush (ADR 4877). `None` for any other paint, and the glyph stays a
    /// path.
    fn run_fill(&mut self, command: &Command) -> Option<(RunFill, f32, Decided)> {
        let Command::Fill { paint, .. } = command else {
            return None;
        };
        match paint {
            Paint::Solid(color) => {
                let (fill, decided) = self.paint_text(command, true);
                Some((RunFill::Colour(fill), color.a, decided))
            }
            // Windows' XPS print path printed a run's text and none of its gradient brush (CI run
            // 47771875350), while the path the same brush fills prints; the run keeps the text as
            // a trace no eight-bit pixel shows (ADRs 4877, 4898).
            Paint::Shading(_) => Some((RunFill::Trace, 1.0, None)),
            _ => None,
        }
    }

    /// Counts a written colour [`PageWriter::paint_text`] decided.
    fn note_colour(&mut self, decided: Option<Result<usize, ColourAsSrgb>>) {
        match decided {
            Some(Ok(part)) => {
                self.native = self.native.saturating_add(1);
                self.profiles.insert(part);
            }
            Some(Err(reason)) => self.as_srgb.push(reason),
            None => {}
        }
    }

    fn opacity_and_transform(&mut self, alpha: f32, transform: Transform) {
        if alpha < 1.0 {
            let _ = write!(self.out, " Opacity=\"{alpha}\"");
        }
        if transform != Transform::IDENTITY {
            let _ = write!(self.out, " RenderTransform=\"{}\"", matrix(transform));
        }
    }

    /// ECMA-388 section 18.6's pen from §8.4.3's line parameters and the join `join` the path's
    /// mitres decide (ADRs 4423, 4894).
    fn pen(&mut self, stroke: &Stroke, join: &str) {
        let cap = match stroke.cap {
            LineCap::Butt => "Flat",
            LineCap::Round => "Round",
            LineCap::Square => "Square",
        };
        let _ = write!(
            self.out,
            " StrokeThickness=\"{}\" StrokeStartLineCap=\"{cap}\" StrokeEndLineCap=\"{cap}\" \
             StrokeDashCap=\"{cap}\" StrokeLineJoin=\"{join}\"",
            stroke.width
        );
        if join == "Miter" {
            let _ = write!(
                self.out,
                " StrokeMiterLimit=\"{}\"",
                stroke.miter_limit.max(1.0)
            );
        }
        if !stroke.dash_array.is_empty() {
            // Section 18.6.4 states dashes in multiples of the thickness, §8.4.3.6 in user-space
            // units: each is divided by the width, in `f64` so that the reader's product returns
            // the list's `f32`. `pdf-model` hands over an even array, an odd one already stated
            // twice (§8.4.3.6's cycle); an odd one from elsewhere is doubled the same way.
            let width = f64::from(stroke.width);
            let mut lengths: Vec<f32> = stroke.dash_array.clone();
            if lengths.len() % 2 == 1 {
                lengths.extend_from_slice(&stroke.dash_array);
            }
            let dashes: Vec<String> = lengths
                .iter()
                .map(|length| (f64::from(*length) / width).to_string())
                .collect();
            let _ = write!(
                self.out,
                " StrokeDashArray=\"{}\" StrokeDashOffset=\"{}\"",
                dashes.join(" "),
                f64::from(stroke.dash_phase) / width
            );
        }
    }

    /// An image the oracle draws by §10.7.4's pixel centres, as the oracle's own samples at whole
    /// job pixels under the image's square as a clip (ADR 4470).
    ///
    /// §10.7.4 colours each device pixel of an unsmoothed image by the sample its centre maps back
    /// to; those are the samples written, one a pixel, so a consumer at the job's resolution has
    /// nothing left to resample, and the square's edge is the clip's, drawn as any other.
    fn image_by_centres(
        &mut self,
        image: &Image,
        transform: Transform,
        alpha: f32,
    ) -> Result<(), WriteError> {
        let extent = (self.target.width, self.target.height);
        let Some(samples) =
            render_cpu::unsmoothed_on_device(image, transform, self.target.transform, extent)
        else {
            // No inverse, or no pixel reached: the oracle draws nothing of it either.
            return Ok(());
        };
        // The pixels' rectangle in page space: the unit square onto `width × height` pixels from
        // (left, top), its first row at the top, then the job's matrix undone.
        let on_device = Transform::new(
            float(samples.width),
            0.0,
            0.0,
            -float(samples.height),
            float(samples.left),
            float(samples.top.saturating_add(samples.height)),
        );
        let to_page = self
            .target
            .transform
            .invert()
            .ok_or(WriteError::Inconsistent(self.index))?;
        let png = crate::image::encode(samples.width, samples.height, &samples.data)
            .map_err(WriteError::Png)?;
        // ADR 5083: the unit square's corners are written already placed, as `open_clip` writes.
        let mut square = Path::new();
        square.extend(&[
            PathCommand::MoveTo(Point::new(0.0, 0.0)),
            PathCommand::LineTo(Point::new(1.0, 0.0)),
            PathCommand::LineTo(Point::new(1.0, 1.0)),
            PathCommand::LineTo(Point::new(0.0, 1.0)),
            PathCommand::Close,
        ]);
        let mut placed = Path::new();
        placed.extend_transformed(&square, transform);
        let _ = write!(
            self.out,
            "<Canvas><Canvas.Clip><PathGeometry FillRule=\"NonZero\" Figures=\"{}\"/></Canvas.Clip>",
            path_data(&placed, None)
        );
        self.elements = self.elements.saturating_add(3);
        let name = self.image_parts.name_for(png, ImagePart::Png);
        self.image_path(
            name,
            (f64::from(samples.width), f64::from(samples.height)),
            on_device.then(to_page),
            alpha,
        );
        self.out.push_str("</Canvas>");
        Ok(())
    }

    /// Counts an image a job that asked for JPEGs passed through wrote as PNG, and why.
    fn png_for(&mut self, reason: ImageAsPng) {
        if self.verdicts.asked() {
            self.as_png.push(reason);
        }
    }

    /// A qualifying codestream as a JPEG part, its `Viewbox` the frame at the resolution section
    /// 9.1.5.1's precedence gives it (ADR 4493).
    fn jpeg_path(&mut self, passed: &Passed, transform: Transform, alpha: f32) {
        let name = self
            .image_parts
            .name_for(passed.codestream.to_vec(), ImagePart::Jpeg);
        self.image_path(name, passed.facts.viewbox(), transform, alpha);
    }

    /// The image part `name` placed over the unit square of `transform`, `viewbox` its extent in
    /// its own coordinate space (section 13.4.1).
    fn image_path(
        &mut self,
        name: String,
        (width, height): (f64, f64),
        transform: Transform,
        alpha: f32,
    ) {
        let reference = names::reference(&self.part_name(), &format!("/{name}"));
        let _ = write!(self.out, "<Path Data=\"M0,0 L1,0 L1,1 L0,1 Z\"");
        self.opacity_and_transform(alpha, transform);
        let _ = write!(
            self.out,
            "><Path.Fill><ImageBrush ImageSource=\"{reference}\" Viewbox=\"0,0,{width},{height}\" \
             ViewboxUnits=\"Absolute\" Viewport=\"0,0,1,1\" ViewportUnits=\"Absolute\" \
             TileMode=\"None\" Transform=\"1,0,0,-1,0,1\"/></Path.Fill></Path>"
        );
        self.elements = self.elements.saturating_add(3);
        if !self.images.contains(&name) {
            self.images.push(name);
        }
    }

    /// The oracle's raster of commands `0..=last` over `pixels`, placed where it stands.
    fn region(
        &mut self,
        last: usize,
        construct: Construct,
        pixels: [u32; 4],
        whole_page: bool,
    ) -> Result<(), WriteError> {
        let [x0, y0, x1, y1] = pixels;
        let width = x1.saturating_sub(x0);
        let height = y1.saturating_sub(y0);
        if width == 0 || height == 0 {
            return Ok(());
        }
        let to_list = self
            .target
            .transform
            .invert()
            .ok_or(WriteError::Inconsistent(self.index))?;
        let mut shown = self.shown(last, pixels, whole_page);
        let rows = band_rows(width, height, self.band_pixels);
        let mut bytes = 0usize;
        let mut bands = 0u32;
        if rows >= height {
            let target = TargetSpec {
                width,
                height,
                transform: self
                    .target
                    .transform
                    .then(Transform::translate(-float(x0), -float(y0))),
            };
            let raster = render_cpu::CpuRasterizer::new()
                .rasterize(&shown, target)
                .map_err(|error| self.raster_error(&error))?;
            bytes = self.place_raster(&raster, [x0, y0, x1, y1], to_list)?;
            bands = 1;
        } else {
            // RFC 0017 section 3.8's bands (ADR 4999): each a window of the page's own grid, so
            // that a row is the same pixels whichever band holds it, and the next band starts on
            // the row this one ends on.
            let mut top = y0;
            while top < y1 {
                let bottom = top.saturating_add(rows).min(y1);
                let window = render_cpu::Shown {
                    left: x0,
                    top,
                    width,
                    height: bottom.saturating_sub(top),
                };
                let raster = render_cpu::CpuRasterizer::new()
                    .rasterize_window(&shown, self.target, window)
                    .map_err(|error| self.raster_error(&error))?;
                let band = self.place_raster(&raster, [x0, top, x1, bottom], to_list)?;
                bytes = bytes.saturating_add(band);
                bands = bands.saturating_add(1);
                top = bottom;
            }
        }
        let commands = shown.split_off_commands(0).len();
        self.regions.tables = Some(shown);
        let rect = Rect::from_corners(
            to_list.apply(Point::new(float(x0), float(y0))),
            to_list.apply(Point::new(float(x1), float(y1))),
        );
        self.fallbacks.push(Fallback {
            page: self.index,
            rect,
            construct,
            whole_page,
            pixels: u64::from(width).saturating_mul(u64::from(height)),
            bytes,
            bands,
            commands,
        });
        Ok(())
    }

    /// The page's list holding, of its commands `0..=last`, those that can mark `pixels`: every
    /// one of them where the whole page is asked for or its planes are drawn from them all.
    ///
    /// The same pixels there as the page's list up to `last` draws. A command is left out only
    /// where its bound, grown, misses `pixels`, which is the rasteriser's own condition for
    /// leaving it out (ADRs 1841 and 10212). It is [`Regions::tables`] lent out, and the caller
    /// gives it back emptied.
    fn shown(&mut self, last: usize, pixels: [u32; 4], whole_page: bool) -> DisplayList {
        let page = self.list;
        let near = if whole_page {
            None
        } else {
            self.regions
                .near
                .get_or_init(|| Near::of(page, &self.target))
                .as_ref()
        };
        let Some(near) = near else {
            let mut prefix = page.clone();
            prefix.split_off_commands(last.saturating_add(1));
            return prefix;
        };
        let mut shown = self
            .regions
            .tables
            .take()
            .unwrap_or_else(|| no_commands(page));
        for index in near.touching(last, pixels) {
            if let Some(command) = page.commands().get(index) {
                shown.push(command.clone());
            }
        }
        shown
    }

    /// `raster`, the oracle's pixels over the device rectangle `pixels`, as a PNG image placed
    /// there: the unit square onto the rectangle, its first row at the top (§8.9.4), then back into
    /// the list's space. Answers the PNG's bytes.
    fn place_raster(
        &mut self,
        raster: &Raster,
        pixels: [u32; 4],
        to_list: Transform,
    ) -> Result<usize, WriteError> {
        let png = encode_raster(raster)?;
        let bytes = png.len();
        self.place_png(png, pixels, to_list);
        Ok(bytes)
    }

    /// `png`, an image of the device rectangle `pixels`, placed there as [`Self::place_raster`] says.
    fn place_png(&mut self, png: Vec<u8>, [x0, y0, x1, y1]: [u32; 4], to_list: Transform) {
        let width = x1.saturating_sub(x0);
        let height = y1.saturating_sub(y0);
        let placement =
            Transform::new(float(width), 0.0, 0.0, -float(height), float(x0), float(y1))
                .then(to_list);
        let name = self.image_parts.name_for(png, ImagePart::Png);
        self.image_path(name, (f64::from(width), f64::from(height)), placement, 1.0);
    }

    /// The oracle's refusal to draw a region of this page.
    fn raster_error(&self, error: &render_cpu::CpuRasterError) -> WriteError {
        WriteError::Raster {
            page: self.index,
            reason: error.to_string(),
        }
    }
}

/// `list` with none of its commands: its clips, masks, images and page.
fn no_commands(list: &DisplayList) -> DisplayList {
    let mut tables = list.clone();
    tables.split_off_commands(0);
    tables
}

/// How many rows each band of a region `width` × `height` pixels holds under `budget`: the whole
/// region where it is within the budget or none is given, else as many whole rows of its width as
/// the budget holds, and at least one (ADR 4999). A row is at most `MAX_EXTENT`, 2^24 pixels, so a
/// budget the size of a frame's holds many.
fn band_rows(width: u32, height: u32, budget: Option<NonZeroU64>) -> u32 {
    let Some(budget) = budget else {
        return height;
    };
    let rows = budget
        .get()
        .checked_div(u64::from(width))
        .unwrap_or(u64::MAX);
    u32::try_from(rows)
        .unwrap_or(u32::MAX)
        .clamp(1, height.max(1))
}

/// A command's device extent; a group's is its elements' union.
/// Each reason in `reasons`, counted.
/// The canvases a tiled glyph's cell is written inside, beyond the page's own clips: the root's,
/// the visual's and the copy's.
const BRUSH_CANVASES: usize = 3;

/// One command being written as its portions ([`PageWriter::open_object`]).
#[derive(Clone, Copy)]
struct Object {
    /// Whether the portions stand in a canvas of their own.
    own_canvas: bool,
    /// The opacity each portion states.
    alpha: f32,
}

/// How far, in device pixels, the cover of a masked tiled stroke reaches past its outline's
/// bounds on each side ([`PageWriter::masked_tiled_stroke`]): two, so that no pixel the outline
/// touches is one the cover only partly covers.
const COVER_MARGIN: f32 = 2.0;

/// Whether `test` holds for `command` and for every command a group or a shaped object holds.
fn tile_command(command: &Command, test: impl Fn(&Command) -> bool + Copy) -> bool {
    test(command)
        && match command {
            Command::Group { commands, .. } => {
                commands.iter().all(|inner| tile_command(inner, test))
            }
            Command::Shaped { object, .. } => tile_command(object, test),
            _ => true,
        }
}

fn tally<T: Ord + Copy>(reasons: &[T]) -> BTreeMap<T, usize> {
    let mut counted = BTreeMap::new();
    for reason in reasons {
        let count: &mut usize = counted.entry(*reason).or_default();
        *count = count.saturating_add(1);
    }
    counted
}

/// A pixel count as a coordinate: exact, since a raster's extent is below `MAX_EXTENT`, 2^24.
#[expect(
    clippy::cast_precision_loss,
    reason = "a raster extent is at most 2^24, which f32 holds exactly"
)]
pub(super) fn float(pixels: u32) -> f32 {
    pixels as f32
}

fn union(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn area(pixels: [u32; 4]) -> u64 {
    u64::from(pixels[2].saturating_sub(pixels[0]))
        .saturating_mul(u64::from(pixels[3].saturating_sub(pixels[1])))
}

/// A hash of a path's numbers, for finding its repeats.
fn digest(path: &Path) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for command in path.commands() {
        std::mem::discriminant(command).hash(&mut hasher);
        let mut point = |p: &Point| {
            p.x.to_bits().hash(&mut hasher);
            p.y.to_bits().hash(&mut hasher);
        };
        match command {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => point(p),
            PathCommand::CurveTo(a, b, c) => {
                point(a);
                point(b);
                point(c);
            }
            PathCommand::Close => {}
        }
    }
    hasher.finish()
}

/// The decoded samples as PNG (ADR 4426 point 2), through [`crate::image::encode`].
fn encode(image: &Image) -> Result<Vec<u8>, WriteError> {
    crate::image::encode_image(image).map_err(WriteError::Png)
}

/// The oracle's drawing of a mask's values ([`PageWriter::raster_mask`]) as a PNG of black under
/// the alpha the brush reads. The page is opaque white and the rectangle on it black, so each pixel
/// is grey: its red is its value.
fn mask_png(raster: &Raster) -> Result<Vec<u8>, WriteError> {
    let alpha: Vec<u8> = raster
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [0, 0, 0, u8::MAX.saturating_sub(pixel[0])])
        .collect();
    crate::image::encode(raster.width, raster.height, &alpha).map_err(WriteError::Png)
}

fn encode_raster(raster: &Raster) -> Result<Vec<u8>, WriteError> {
    crate::image::encode(raster.width, raster.height, &raster.data).map_err(WriteError::Png)
}

/// The clip each stroke of `commands` is drawn in, by the path it strokes, through every group's,
/// shaped object's and soft mask's own commands but a mask's (ADR 5061's strokes stated last).
fn stroke_clips(commands: &[Command], clips: &mut HashMap<usize, Option<ClipId>>) {
    for command in commands {
        match command {
            Command::Stroke { path, clip, .. } => {
                clips.insert(runs::stroke_key(path), *clip);
            }
            Command::Group { commands, .. } => stroke_clips(commands, clips),
            Command::Shaped { object, .. } => {
                stroke_clips(std::slice::from_ref(object.as_ref()), clips);
            }
            _ => {}
        }
    }
}

//! Check 3's Windows half (ADR 4428 point 2, ADR 4528): a document and the PDF that "Microsoft
//! Print to PDF" made of `quorra-print`'s job, both read by this tree, compared.
//!
//! ```text
//! cargo run -p print-windows --example printed_check -- [--raster | --strips DPI] <original.pdf> <printed.pdf> [COPIES [TEXT]]
//! ```
//!
//! `--raster` reads a job sent as the oracle's raster (`--raster`, and `--raster --route gdi`,
//! ADR 5054): its pages are images and hold no text, so the text and the field values are not
//! read and an image is expected; the page count, the size and the similarity are held as for any
//! job.
//!
//! `--strips DPI` is `--raster` for a job sent through GDI at `DPI`, the job's report's
//! `resolution:` line: its page is [`STRIP_ROWS`]-row strips placed edge to edge, and both pages
//! are compared at [`strip_grain`]'s resolution, the coarsest at or above 72 dpi at which every
//! strip is a whole number of pixels (ADR 5085). At 72 dpi a strip's edge falls inside a pixel,
//! and there this tree's image edge at its coverage — ISO 32000-2 §10.7.4's departure (1) — leaves
//! each boundary pixel partly uncovered by both strips: a seam the reading made, not the print.
//!
//! A printed page that holds an image where the job sent vectors — the driver's raster of a region
//! it drew itself, a path's tiled brush among them (ADR 5093) — is read at that image's resolution
//! and reduced by the oracle's area average ([`read_reduced`], ADR 5158): drawn at 72 dpi, the
//! image's samples would be read by a page laid out on another grid than the one the job was.
//!
//! `COPIES` is the count the job printed, which its report's `copies:` line states — 1 where the
//! queue's default stood, as it does for a silent job whatever the document's Table 147
//! `/NumCopies` asks (ADR 4546). Each copy is the original's pages again, so the printed PDF holds
//! that many times as many; a document's `/NumCopies` printed by a job that was not given it is a failure
//! here, not a pass.
//!
//! `TEXT`, where given, is a line the original sets, which the printed page's text must hold,
//! white space aside: text the package wrote as glyph runs that the print kept as text (ADR 4746);
//! and the printed page must ink at least [`INK_KEPT`] of the pixels the original inks, so that a
//! line kept as text but printed in no colour is a failure (ADR 4840).
//!
//! Prints each figure, and exits 1 naming each failure: a page count other than the copies of the
//! original's, any page's size more than a point from the original's, a text field value the original
//! printed and the printed page's text lacks, a `TEXT` it lacks, an image on the printed page where the package held none, structural
//! similarity below [`SIMILAR`], or a marked fill (an `ICCBased` colour, or a `DeviceCMYK`
//! one under its output intent's profile) whose centre printed more than [`COLOUR_BOUND`] levels
//! from the original's.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "a CI step: a document that does not open stops it loudly, and its figures are its \
              output"
)]

use pdf_render::Rasterizer as _;
// The bands a printed page is held to, which a printed n-up sheet's cells are held to as well
// (ADR 4950).
use print_job::check::sheet::{INK_KEPT, INK_LEVELS, SIMILAR};
use print_job::gdi::STRIP_ROWS;
use render_cpu::CpuRasterizer;
use viewer_core::{
    Answer, Command, DocumentId, Event, PrintPage, Printing, Query, Rendered, Sheet, Viewer,
};

/// How far, in eight-bit levels, a printed marked fill's centre may be from the original's in
/// any channel. Evidence, not derived, as [`SIMILAR`] is: under `--native-colour` the colour was
/// converted by the consumer's colour management from the document's own profile, which this tree
/// does not control (ADR 4626).
const COLOUR_BOUND: u8 = 8;

/// What one document gives the check: its first page under the print intent at 72 dpi, its page
/// count, every page's size in points, and its first page's text.
struct Read {
    page: Box<PrintPage>,
    pages: usize,
    sizes: Vec<(f32, f32)>,
    text: String,
}

fn read(path: &str) -> Read {
    let bytes = std::fs::read(path).expect("the file reads");
    let mut viewer = Viewer::new(800, 800, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    settle(&mut viewer, events);
    let text = match viewer.query(Query::Text) {
        Answer::Text(pages) => pages
            .iter()
            .filter(|page| page.page == 0)
            .map(|page| page.text.to_owned())
            .collect(),
        _ => String::new(),
    };
    let events: Vec<Event> = viewer
        .handle(Command::Print(Printing::Start(Sheet {
            media: None,
            scale: 1.0,
            page_scale: 1.0,
        })))
        .collect();
    let pages = events
        .iter()
        .find_map(|event| match event {
            Event::Printing { pages, .. } => Some(*pages),
            _ => None,
        })
        .expect("the print job starts");
    settle(&mut viewer, events);
    let sizes = (0..pages)
        .map(|index| match viewer.query(Query::PrintSize(index)) {
            Answer::PrintSize(size) => (size.width, size.height),
            _ => panic!("{path}: page {} has no size", index.saturating_add(1)),
        })
        .collect();
    let Answer::PrintPage(page) = viewer.query(Query::PrintPage(0)) else {
        panic!("{path}: the first page does not print");
    };
    Read {
        page,
        pages,
        sizes,
        text,
    }
}

/// Each printed page whose size is more than a point from the original's page it prints, the
/// original's pages coming round again for each copy: a page asks for its own paper in a ticket of
/// its own, so the first page's size says nothing of the second's (ADR 9670).
fn sizes_apart(original: &Read, printed: &Read) -> Vec<String> {
    printed
        .sizes
        .iter()
        .zip(original.sizes.iter().cycle())
        .enumerate()
        .filter(|(_, (got, want))| (got.0 - want.0).abs() > 1.0 || (got.1 - want.1).abs() > 1.0)
        .map(|(index, (got, want))| {
            format!(
                "page {} is {got:?} points, not {want:?}",
                index.saturating_add(1)
            )
        })
        .collect()
}

fn main() {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let usage = USAGE;
    let (raster, strips) = how_sent(&mut arguments);
    let (original, printed, rest) = match arguments.as_slice() {
        [original, printed, rest @ ..] if rest.len() <= 2 => (original, printed, rest),
        _ => panic!("{usage}"),
    };
    let copies = rest.first().map_or(1, |copies| {
        copies
            .parse::<usize>()
            .ok()
            .filter(|copies| *copies > 0)
            .expect("COPIES is a whole number of at least one")
    });
    let line = rest.get(1);
    let original = read(original);
    let printed = read(printed);
    let mut failures = Vec::new();
    let expected = original.pages.saturating_mul(copies);
    println!(
        "pages: {} (expected {expected}: {copies} copies of {})",
        printed.pages, original.pages
    );
    if printed.pages != expected {
        failures.push(format!("{} pages printed of {expected}", printed.pages));
    }
    println!("sizes in points: {:?}", printed.sizes);
    failures.extend(sizes_apart(&original, &printed));
    let size = |read: &Read| {
        read.page
            .target
            .map_or((0, 0), |target| (target.width, target.height))
    };
    let (want, got) = (size(&original), size(&printed));
    println!("size at 72 dpi: original {want:?}, printed {got:?}");
    if want.0.abs_diff(got.0) > 1 || want.1.abs_diff(got.1) > 1 {
        failures.push(format!("the page is {got:?} points, not {want:?}"));
    }
    let compact = |text: &str| -> String { text.chars().filter(|c| !c.is_whitespace()).collect() };
    let text = compact(&printed.text);
    println!("printed text: {:?}", printed.text);
    if let Some(line) = line {
        let found = text.contains(&compact(line));
        println!("line {line:?} found {found}");
        if !found {
            failures.push(format!("the line {line:?} is not in the printed text"));
        }
    }
    for field in original.page.fields.iter().filter(|_| !raster) {
        if field.is_text && !field.printed.is_empty() {
            let found = text.contains(&compact(&field.printed));
            println!("field {:?}: {:?} found {found}", field.field, field.printed);
            if !found {
                failures.push(format!(
                    "field {:?}'s {:?} is not in the printed text",
                    field.field, field.printed
                ));
            }
        }
    }
    println!("images on the printed page: {}", printed.page.images.len());
    if raster && printed.page.images.is_empty() {
        failures.push("no image was printed where the job sent the oracle's raster".to_owned());
    } else if !raster && !printed.page.images.is_empty() {
        failures.push("an image was printed where the package held none".to_owned());
    }
    match (original.page.target, printed.page.target) {
        (Some(target), Some(right)) if want == got => {
            let (target, left, right) =
                drawn(raster, strips, &original.page, &printed.page, target, right);
            let compared = raster_compare::compare(&left, &right).expect("same size");
            println!("{compared:?}");
            if compared.structural_similarity < SIMILAR {
                failures.push(format!(
                    "structural similarity {:.3} is below {SIMILAR}",
                    compared.structural_similarity
                ));
            }
            failures.extend(colours_kept(&original.page, target, &left, &right));
            if line.is_some() {
                failures.extend(ink_failure(&left, &right));
            }
        }
        _ => failures.push("the pages could not be compared pixel for pixel".to_owned()),
    }
    for failure in &failures {
        println!("FAILED: {failure}");
    }
    if !failures.is_empty() {
        std::process::exit(1);
    }
    println!("check 3's Windows half holds");
}

/// The command line's shape.
const USAGE: &str =
    "usage: printed_check [--raster | --strips DPI] <original.pdf> <printed.pdf> [COPIES [TEXT]]";

/// Whether the job was sent as the oracle's raster, and the resolution of its GDI strips where it
/// was sent as those, each option taken off the front of `arguments`.
fn how_sent(arguments: &mut Vec<String>) -> (bool, Option<u32>) {
    match arguments.first().map(String::as_str) {
        Some("--raster") => {
            arguments.remove(0);
            (true, None)
        }
        Some("--strips") => {
            arguments.remove(0);
            let dpi = (!arguments.is_empty())
                .then(|| arguments.remove(0))
                .and_then(|dpi| dpi.parse::<u32>().ok())
                .filter(|dpi| *dpi > 0)
                .expect("--strips takes the job's resolution in whole dots an inch");
            (true, Some(dpi))
        }
        _ => (false, None),
    }
}

/// The original and the printed page drawn for the comparison, and the target they stand at:
/// reduced from the printed image's resolution where the printed page holds one the job did not
/// send as a raster ([`read_reduced`]), else at [`read_at`]'s targets.
fn drawn(
    raster: bool,
    strips: Option<u32>,
    original: &PrintPage,
    printed: &PrintPage,
    target: pdf_render::TargetSpec,
    right: pdf_render::TargetSpec,
) -> (
    pdf_render::TargetSpec,
    pdf_render::Raster,
    pdf_render::Raster,
) {
    let images = (!raster && strips.is_none())
        .then(|| image_dpi(&printed.list))
        .flatten();
    if let Some(dpi) = images {
        return read_reduced(dpi, &original.list, &printed.list, target);
    }
    let (target, right) = read_at(strips, target, right);
    let left = CpuRasterizer::new()
        .rasterize(&original.list, target)
        .expect("the original draws");
    let right = CpuRasterizer::new()
        .rasterize(&printed.list, right)
        .expect("the printed page draws");
    (target, left, right)
}

/// The original's and the printed page's targets as compared: at 72 dpi, or at [`strip_grain`]'s
/// resolution for a job of GDI strips at `strips` dpi.
fn read_at(
    strips: Option<u32>,
    original: pdf_render::TargetSpec,
    printed: pdf_render::TargetSpec,
) -> (pdf_render::TargetSpec, pdf_render::TargetSpec) {
    let Some(dpi) = strips else {
        return (original, printed);
    };
    let grain = strip_grain(dpi);
    println!(
        "read at {:.3} dpi, where each strip of {STRIP_ROWS} rows at {dpi} dpi is a whole number of pixels",
        grain.dpi()
    );
    (grain.target(original), grain.target(printed))
}

/// The resolution of the finest image the printed page holds, in whole dots an inch, where it is
/// at least twice 72 dpi: the driver's raster of a region it drew itself — a path's tiled brush
/// among them (ADR 5093) — whose samples sit on the job's device grid. Its samples across the
/// width of its placement, in points, times 72.
fn image_dpi(list: &pdf_render::DisplayList) -> Option<u32> {
    let finest = list
        .commands()
        .iter()
        .filter_map(|command| match command {
            pdf_render::Command::Image {
                image: pdf_render::ImageSource::Decoded(image),
                transform,
                ..
            } => {
                let across = transform.a.hypot(transform.b);
                (across > 0.0).then(|| f64::from(image.width) * 72.0 / f64::from(across))
            }
            _ => None,
        })
        .fold(0.0_f64, f64::max);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a positive resolution of a page's image, rounded, far inside u32"
    )]
    let dpi = finest.round() as u32;
    (dpi >= 144).then_some(dpi)
}

/// Both pages read the way the oracle draws an image it reduces (ADR 5158): drawn at `dpi`, the
/// printed image's own resolution, so that each is laid out on the grid the job was — Table 74's
/// constant spacing among it, which `pdf_render::snap_lattice` takes at the device scale — and
/// then each block of `dpi / 72` pixels square replaced by its mean, ADR 0025's area average
/// (`pdf_render::Image::area_averaged`, the departure from ISO 32000-2 §10.7.4's point sampling
/// that the oracle takes). Answers the target the reduced rasters stand at, and the two rasters.
fn read_reduced(
    dpi: u32,
    original: &pdf_render::DisplayList,
    printed: &pdf_render::DisplayList,
    target: pdf_render::TargetSpec,
) -> (
    pdf_render::TargetSpec,
    pdf_render::Raster,
    pdf_render::Raster,
) {
    let factor = dpi / 72;
    let fine = Grain {
        dots: u64::from(dpi),
        per: 72,
    };
    let coarse = Grain {
        dots: u64::from(dpi),
        per: 72 * u64::from(factor),
    };
    println!(
        "the printed page holds an image at {dpi} dpi: both pages drawn at {dpi} dpi and \
         area-averaged in blocks of {factor} to {:.3} dpi",
        coarse.dpi()
    );
    let draw = |list: &pdf_render::DisplayList| {
        let raster = CpuRasterizer::new()
            .rasterize(list, fine.target(target))
            .expect("the page draws");
        averaged(&raster, factor)
    };
    (coarse.target(target), draw(original), draw(printed))
}

/// `raster` with each `factor`-square block of pixels replaced by its mean, channel by channel; a
/// block the raster's right or bottom edge cuts is the mean of the pixels it holds.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "pixel indices and sums of one page at a few hundred dpi, far inside u32 and u64"
)]
fn averaged(raster: &pdf_render::Raster, factor: u32) -> pdf_render::Raster {
    let width = raster.width.div_ceil(factor);
    let height = raster.height.div_ceil(factor);
    let stride = usize::try_from(raster.width).expect("a raster's width fits usize");
    let mut data = Vec::with_capacity(
        usize::try_from(u64::from(width) * u64::from(height) * 4).expect("a page fits memory"),
    );
    for row in 0..height {
        let rows = row * factor..((row + 1) * factor).min(raster.height);
        for column in 0..width {
            let columns = column * factor..((column + 1) * factor).min(raster.width);
            let mut sums = [0_u64; 4];
            let mut count = 0_u64;
            for y in rows.clone() {
                for x in columns.clone() {
                    let at = (usize::try_from(y).expect("a row fits usize") * stride
                        + usize::try_from(x).expect("a column fits usize"))
                        * 4;
                    for (sum, &sample) in sums.iter_mut().zip(&raster.data[at..at + 4]) {
                        *sum += u64::from(sample);
                    }
                    count += 1;
                }
            }
            data.extend(sums.map(|sum| {
                u8::try_from((sum + count / 2) / count).expect("a mean of bytes is a byte")
            }));
        }
    }
    pdf_render::Raster {
        width,
        height,
        format: raster.format,
        data,
    }
}

/// The resolution at which a strip of [`STRIP_ROWS`] rows at `dpi` is a whole number of pixels,
/// the smallest such at or above 72 dpi, as the fraction `dots / 72` of 72 dpi's pixels: `n`
/// pixels a strip at `dpi * n / STRIP_ROWS` dpi, with `n` the least whole number not below
/// `72 * STRIP_ROWS / dpi`. The strips start at the sheet's top row, so every boundary between two
/// then falls on a pixel boundary (ADR 5085); at 600 dpi it is 8 pixels a strip at 75 dpi.
struct Grain {
    /// The numerator over [`Self::per`].
    dots: u64,
    /// The denominator: 72 times [`STRIP_ROWS`].
    per: u64,
}

fn strip_grain(dpi: u32) -> Grain {
    let rows = u64::from(STRIP_ROWS);
    // A resolution under 2^32 times at most 72 * 64 pixels, far inside u64.
    let per = rows.saturating_mul(72);
    let pixels = per.div_ceil(u64::from(dpi)).max(1);
    Grain {
        dots: u64::from(dpi).saturating_mul(pixels),
        per,
    }
}

impl Grain {
    /// The resolution in dots an inch, for the report.
    fn dpi(&self) -> f64 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a resolution times a strip's rows, far below 2^52"
        )]
        let dpi = 72.0 * self.dots as f64 / self.per as f64;
        dpi
    }

    /// `target` drawn at this grain: the page's transform followed by the scale, and the
    /// raster's size the page's at that scale in whole pixels, rounded up so that no row is cut.
    fn target(&self, target: pdf_render::TargetSpec) -> pdf_render::TargetSpec {
        let grow = |pixels: u32| -> u32 {
            u32::try_from(
                u64::from(pixels)
                    .saturating_mul(self.dots)
                    .div_ceil(self.per),
            )
            .expect("a page at 72 dpi times a scale of a few fits u32")
        };
        #[expect(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            reason = "a scale between 1 and a few, which f32 holds to far finer than a pixel"
        )]
        let scale = (self.dots as f64 / self.per as f64) as f32;
        pdf_render::TargetSpec {
            width: grow(target.width),
            height: grow(target.height),
            transform: target
                .transform
                .then(pdf_render::Transform::scale(scale, scale)),
        }
    }
}

/// A failure where `printed` inks under [`INK_KEPT`] of the pixels `original` inks.
fn ink_failure(original: &pdf_render::Raster, printed: &pdf_render::Raster) -> Option<String> {
    let (inked, kept) = ink_kept(original, printed);
    println!("ink: {kept} of the original's {inked} inked pixels printed inked");
    #[expect(
        clippy::cast_precision_loss,
        reason = "pixel counts of one page at 72 dpi, far below 2^52"
    )]
    let share = if inked == 0 {
        1.0
    } else {
        kept as f64 / inked as f64
    };
    (share < INK_KEPT).then(|| {
        format!("{kept} of the original's {inked} inked pixels printed inked, under {INK_KEPT}")
    })
}

/// The pixels `original` inks ([`INK_LEVELS`] below paper in some channel), and how many of them
/// `printed` inks too.
fn ink_kept(original: &pdf_render::Raster, printed: &pdf_render::Raster) -> (u64, u64) {
    let inked = |pixel: &[u8; 4]| pixel.iter().take(3).any(|&level| level < 255 - INK_LEVELS);
    let mut counts = (0_u64, 0_u64);
    for (want, got) in original
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(printed.data.as_chunks::<4>().0)
    {
        if inked(want) {
            counts.0 = counts.0.saturating_add(1);
            counts.1 = counts.1.saturating_add(u64::from(inked(got)));
        }
    }
    counts
}

/// Each fill the original's print interpretation marked (ADR 4618), read at its centre
/// on both drawings: printed and compared, and a failure past [`COLOUR_BOUND`].
fn colours_kept(
    original: &PrintPage,
    target: pdf_render::TargetSpec,
    left: &pdf_render::Raster,
    right: &pdf_render::Raster,
) -> Vec<String> {
    let mut failures = Vec::new();
    for mark in original.colours.iter().filter(|mark| !mark.stroke) {
        let Some(bounds) = mark.path.bounds(mark.transform.then(target.transform)) else {
            continue;
        };
        let centre = |low: f32, high: f32| {
            // A pixel index inside a page this example drew: finite and non-negative.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the centre of a box on a raster of at most a page's pixels"
            )]
            let at = f32::midpoint(low, high).max(0.0) as usize;
            at
        };
        let (x, y) = (
            centre(bounds.min.x, bounds.max.x),
            centre(bounds.min.y, bounds.max.y),
        );
        let pixel = |raster: &pdf_render::Raster| -> Option<[u8; 3]> {
            let width = usize::try_from(raster.width).ok()?;
            let at = y.checked_mul(width)?.checked_add(x)?.checked_mul(4)?;
            raster.data.get(at..at.checked_add(3)?)?.try_into().ok()
        };
        let (Some(want), Some(got)) = (pixel(left), pixel(right)) else {
            failures.push(format!("the marked fill at ({x}, {y}) is off the page"));
            continue;
        };
        let worst = want
            .iter()
            .zip(got)
            .map(|(want, got)| want.abs_diff(got))
            .max()
            .unwrap_or(0);
        println!(
            "marked fill {:?} at ({x}, {y}): original {want:?}, printed {got:?}",
            mark.components
        );
        if worst > COLOUR_BOUND {
            failures.push(format!(
                "the marked fill {:?} printed {got:?} for {want:?}, past {COLOUR_BOUND} levels",
                mark.components
            ));
        }
    }
    failures
}

/// Answers whatever renders the events asked for, so that the viewer holds a frame.
fn settle(viewer: &mut Viewer, events: Vec<Event>) {
    for event in events {
        let Event::NeedsRender(request) = event else {
            continue;
        };
        let raster = CpuRasterizer::new()
            .rasterize(&request.list, request.target)
            .expect("the CPU backend draws this page");
        let more: Vec<Event> = viewer
            .handle(Command::RenderReady {
                token: request.token,
                rendered: Rendered::Raster(raster),
            })
            .collect();
        settle(viewer, more);
    }
}

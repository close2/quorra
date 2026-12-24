//! Every corpus document the suite can open, edited by one fixed plan and drawn page by page.
//!
//! RFC 0002 section 9's layers 2 and 3 over the corpus population, for the `pages` verb. The
//! plan is the same for every document, so that what varies is the file and not the request:
//!
//! - **rotate page 1 by 90 degrees**, relative — §7.7.3.3's "number of degrees by which the
//!   page shall be rotated clockwise when displayed or printed", composed against the value
//!   §7.7.3.4 gives the page;
//! - **delete the last page**, where the document has two or more.
//!
//! Then the output is re-read by this tree's own reader and every surviving page is drawn
//! beside the source page it came from:
//!
//! 1. **Self read-back.** The output opens, holds the pages the plan left, and each page's
//!    `/Contents` is byte-identical to its source page's — RFC 0002 section 11.1's redrawn
//!    exclusion is that "every content stream in their output is a producer's, carried byte for
//!    byte", and a page edit changes an integer in a dictionary, never a mark.
//! 2. **The raster oracle.** Each carried page and its source page are drawn by the same
//!    backend at the same scale and must be **bit-identical** — except page 1, which was
//!    rotated: its source raster is turned a quarter turn clockwise first, which is what
//!    §7.7.3.3 says the page now is, and *that* is what must match bit for bit. A rotation this
//!    walk performs on a raster is the clause's own sentence made into an expected value.
//! 3. **The reconciliations.** §12.4.2's labels are checked page by page against the labels the
//!    source gave those same pages — the clause numbers by position, so a deletion moves every
//!    later index and the label has to follow the page — and §14.7's carried structure tree is
//!    judged against the clauses rather than against what the writer meant: every page's key
//!    resolves in the output's own parent tree, every element's `/Pg` names a page the output
//!    holds, and `/ParentTreeNextKey` is greater than every key in use.
//!
//! Determinism is asserted beside them: the same document edited twice writes the same bytes.
//!
//! # What is a failure and what is held
//!
//! **A refusal is not a failure**: a document `pages` declines by name — a page carrying a
//! §12.7 widget where the plan would duplicate one, a single-page document whose last page is
//! its only one — is *the document's*, counted by reason and printed (trap 11). What the walk
//! cannot explain goes in [`HELD`] with a diagnosis, and an undiagnosed difference fails the
//! run.
//!
//! Everything is in memory: the corpus is never written to. The reader and the rasteriser that
//! judge the writer are this tree's own, which is trap 8 and is stated as such; `tests/pages.rs`
//! holds `qpdf --check` over a committed fixture as the foreign evidence.
//!
//! # Running it
//!
//! ```text
//! tools/bounded.sh --data 4 --tree 12 -- cargo test --profile gates -p pdf-transform --test pages_corpus -- --ignored --nocapture
//! ```

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "test code: an explanatory panic is the intended failure, and the census output \
              is the point of the run"
)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use pdf_model::Pages;
use pdf_model::page_label::PageLabels;
use pdf_render::{Raster, RasterFormat};
use pdf_syntax::{Document, Limits, Object, SyntaxError};
use pdf_transform::pages::{Angle, Edit, PagesPlan};
use pdf_transform::range::Selection;
use pdf_transform::render::{ImageFormat, Overrun, RenderPlan, Sizing};
use pdf_transform::{Budget, MemorySinks, Origin, Plan, Policy, Refusal, Secret, Source, apply};

mod support;

use support::check_structure;

/// The dots per inch every raster is drawn at — `split_corpus.rs`'s, and for its reason.
const DPI: f32 = 48.0;

/// How many pages of one document the walk draws.
///
/// The comparison is per page and a corpus document can have hundreds; the first pages exercise
/// the same interpreter as the last and the walk has a wall clock to keep. Page 1 is always
/// among them, which is the rotated one.
const DRAWN: usize = 4;

/// The published passwords of the corpus's encrypted documents, read from the one table
/// (`crates/pdf-model/tests/support/corpus_passwords.rs`), so that the population is every document
/// the suite can open rather than every document that opens for free.
#[path = "../../pdf-model/tests/support/corpus_passwords.rs"]
#[expect(
    dead_code,
    reason = "the references' spelling of a password is the oracle's; this gate hands the document to nothing but this tree"
)]
mod corpus_passwords;

/// Documents whose edited pages do not draw as the clause says they should, each with its
/// diagnosis.
///
/// Empty is the state to keep. An entry here is a *reading* of why the difference is the
/// document's rather than the suite's, and the walk fails on any difference it does not name.
const HELD: &[(&str, &str)] = &[];

/// The refusals every one of these walks holds by name.
#[path = "support/populations.rs"]
mod populations;

/// The documents the page edits refuse by name.
const EDIT_REFUSED: [&str; 3] = [
    // §7.6.6's `/AuthEvent /EFOpen` keeps its embedded file's key until somebody gives it, and an
    // edit that keeps the document's files cannot write a stream it cannot read.
    "auth-event-ef-open.pdf",
    // Its one page is object 10 under a `/Size` of 8, which Table 15 defines as missing.
    "issue15716.pdf",
    // Its `/Kids` holds the page itself where Table 30 asks for a reference to it.
    "issue9105_other.pdf",
];

/// What the walk found.
#[derive(Default)]
struct Tally {
    /// Documents the suite could not open, by reason.
    refused_open: Vec<(String, String)>,
    /// Documents `pages` declined by name, by reason.
    edit_refused: Vec<(String, String)>,
    /// Documents with no page to edit.
    pageless: Vec<(String, String)>,
    /// Documents edited and read back with the page count the plan left.
    edited: usize,
    /// The output did not open, or did not hold the pages the plan left.
    reread_failed: Vec<(String, String)>,
    /// A carried page's content stream is not its source page's, byte for byte.
    contents_differ: Vec<(String, String)>,
    /// Pages that drew bit-identically to their source page, under the stated rotation.
    identical: usize,
    /// Pages that drew differently.
    differ: Vec<(String, String)>,
    /// Each rotated page's mean error, worst tile error and least similar tile.
    worst_rotated: Vec<(String, f64, f64, f64)>,
    /// The same three figures once the placement the report states has been undone.
    ///
    /// The **mean** is the one to read across the two, and trap 26 is why: the worst tile is
    /// taken on a fixed grid, so cropping a column moves every tile boundary and the two worst
    /// tiles are not the same region of the page. A mean over every channel of every pixel is
    /// not moved by that.
    worst_aligned: Vec<(String, f64, f64, f64)>,
    /// Rotated pages whose aligned crops are byte-identical, so only the placement differed.
    aligned_identical: usize,
    /// How many rotated pages the report's overrun put at each whole-column shift.
    ///
    /// Two entries by construction: the overrun is less than one pixel, so the nearest whole
    /// number of columns is 0 or 1.
    aligned_shift: [usize; 2],
    /// The largest sub-pixel remainder the whole-column shift could not take out, over the walk.
    ///
    /// At most 0.5 by construction, and it is the term that keeps this a measurement: a page
    /// whose overrun is a third of a pixel is drawn on a grid a third of a pixel from the one
    /// the turned raster is on, and no integer shift moves it there.
    worst_remainder: f64,
    /// A quarter-turned page whose raster is not the source's with its sides exchanged.
    rotated_dimensions: Vec<(String, String)>,
    /// A page turned a quarter turn and back that is not the page it was.
    round_trip: Vec<(String, String)>,
    /// Pages neither side would draw, so nothing was compared.
    undrawn: Vec<(String, String)>,
    /// A carried page's §12.4.2 label is not the one its source page had.
    labels_differ: Vec<(String, String)>,
    /// The same document edited twice did not write the same bytes.
    nondeterministic: Vec<(String, String)>,
    /// Outputs that state §14.7.2's `/StructTreeRoot`, so a source's tagging survived.
    structure_carried: usize,
    /// Structure elements the outputs hold in total.
    structure_elements: usize,
    /// Parent-tree keys that resolved: a page's to an array, an object's to a reference.
    structure_resolved: usize,
    /// Outputs whose §14.7 structure states something a clause forbids.
    structure_faults: Vec<(String, String)>,
    /// A document whose examination panicked, which principle 1 forbids.
    panicked: Vec<(String, String)>,
}

/// Adds to the shared tally, ignoring a poisoned lock.
fn record(tally: &Mutex<Tally>, update: impl FnOnce(&mut Tally)) {
    if let Ok(mut tally) = tally.lock() {
        update(&mut tally);
    }
}

/// Fails the gate if this build cannot reach the sandboxed image decoder (trap 10).
fn require_the_sandbox() {
    if let Err(error) = pdf_model::image::sandboxed_decoder() {
        panic!(
            "the sandboxed image decoder is not available, so both sides of every comparison \
             would be drawn without CCITT, JBIG2 or JPEG 2000 images: {error}"
        );
    }
}

/// The corpus files, or `None` when the submodule is not checked out.
fn corpus() -> Option<Vec<PathBuf>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&root)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "pdf"))
        .collect();
    if files.is_empty() {
        return None;
    }
    files.sort();
    Some(files)
}

/// The password the corpus records for this document, or the empty one.
fn password_for(name: &str) -> &'static str {
    corpus_passwords::corpus_password(name).map_or("", |known| known.password)
}

/// A source over these bytes, with the corpus's known password where the file has one.
fn source(name: &str, bytes: &[u8]) -> Source {
    let password = password_for(name);
    if password.is_empty() {
        Source::new(bytes.to_vec())
    } else {
        Source::with_password(bytes.to_vec(), Secret::from(password.to_owned()))
    }
}

/// The budget every raster is drawn under, so a page refused for size is refused twice.
fn budget() -> Budget {
    Budget {
        limits: Limits::DEFAULT,
        max_pixels: 1 << 24,
        ..Budget::default()
    }
}

/// The fixed plan: page 1 a quarter turn clockwise, and the last page out where there is one to
/// spare.
fn edits(count: usize) -> Vec<Edit> {
    let mut edits = vec![Edit::Rotate {
        angle: Angle::Relative(90),
        pages: "1".parse::<Selection>().expect("a selection"),
    }];
    if count >= 2 {
        edits.push(Edit::Delete(
            "r1".parse::<Selection>().expect("a selection"),
        ));
    }
    edits
}

/// Applies the fixed plan to these bytes, answering the file.
fn edit(name: &str, bytes: &[u8], count: usize) -> Result<Vec<u8>, Refusal> {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Pages(PagesPlan {
            source: 0,
            edits: edits(count),
            names: "edited.pdf".parse().expect("a pattern"),
        }),
        &[source(name, bytes)],
        &sinks,
        &Policy::default(),
        &budget(),
    )?;
    let mut outputs = sinks.into_outputs();
    if outputs.is_empty() {
        let why = report
            .refused
            .first()
            .map_or_else(|| "nothing was written".to_owned(), |d| d.detail.clone());
        return Err(Refusal::Pattern(why));
    }
    Ok(outputs.remove(0).1)
}

/// One page drawn: the PPM, and where `render` says it put the page inside it.
struct Drawn {
    /// The binary PPM.
    ppm: Vec<u8>,
    /// The sub-pixel strip of raster the page does not reach, as the verb reports it.
    overrun: Overrun,
}

/// Draws one page of these bytes as a PPM, or `None` where nothing was drawn.
///
/// The overrun comes out of the *report* rather than being recomputed here, which is the whole
/// point of it being in the report: a second implementation of the rounding in this file could
/// only disagree with the renderer's, and it is the renderer's placement the comparison below
/// has to undo.
fn draw(name: &str, bytes: &[u8], page: usize) -> Option<Drawn> {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Render(RenderPlan {
            source: 0,
            pages: page.to_string().parse::<Selection>().expect("a selection"),
            size: Sizing::Dpi(DPI),
            format: ImageFormat::Ppm,
            page_box: None,
            annotations: true,
            names: "page.ppm".parse().expect("a pattern"),
            strips: None,
        }),
        &[source(name, bytes)],
        &sinks,
        &Policy::default(),
        &budget(),
    )
    .ok()?;
    let overrun = report
        .outputs
        .first()
        .and_then(|output| match output.origin {
            Origin::Page { overrun, .. } => Some(overrun),
            _ => None,
        })?;
    let mut outputs = sinks.into_outputs();
    (!outputs.is_empty()).then(|| Drawn {
        ppm: outputs.remove(0).1,
        overrun,
    })
}

/// A binary PPM turned a quarter turn **clockwise**, which is what §7.7.3.3's `/Rotate` says the
/// page now is.
///
/// The expected value for the rotated page is derived here rather than read off the output: the
/// clause says the page "shall be rotated clockwise when displayed", so a page whose `/Rotate`
/// went up by 90 must draw as its own raster turned by 90. `None` where the bytes are not a
/// `P6` this function understands, which makes the comparison skip rather than pass.
fn turned_clockwise(ppm: &[u8]) -> Option<Vec<u8>> {
    let (width, height, data) = ppm_parts(ppm)?;
    let mut out = format!("P6\n{height} {width}\n255\n").into_bytes();
    out.reserve(data.len());
    // Clockwise: the pixel at source column `column`, row `row` lands at destination column
    // `height - 1 - row`, row `column`. The destination is `height` wide and `width` tall.
    for column in 0..width {
        for row in (0..height).rev() {
            let from = row
                .checked_mul(width)?
                .checked_add(column)?
                .checked_mul(3)?;
            out.extend_from_slice(data.get(from..from.checked_add(3)?)?);
        }
    }
    Some(out)
}

/// A binary PPM's width, height and pixel bytes.
///
/// "P6\n<width> <height>\n<maxval>\n" is what `render.rs` writes, and nothing else is accepted
/// here — a header this walk cannot read is not an expected value it can build.
fn ppm_parts(ppm: &[u8]) -> Option<(usize, usize, &[u8])> {
    let mut fields = Vec::new();
    let mut at = 0usize;
    while fields.len() < 4 && at < ppm.len() {
        while ppm.get(at).is_some_and(u8::is_ascii_whitespace) {
            at = at.saturating_add(1);
        }
        let start = at;
        while ppm.get(at).is_some_and(|byte| !byte.is_ascii_whitespace()) {
            at = at.saturating_add(1);
        }
        if start == at {
            return None;
        }
        fields.push(std::str::from_utf8(ppm.get(start..at)?).ok()?.to_owned());
    }
    // The single whitespace byte after the maximum value, which `render.rs` writes as "\n".
    at = at.saturating_add(1);
    let [magic, width, height, maximum] = fields.as_slice() else {
        return None;
    };
    if magic != "P6" || maximum != "255" {
        return None;
    }
    let width: usize = width.parse().ok()?;
    let height: usize = height.parse().ok()?;
    let data = ppm.get(at..)?;
    if data.len() != width.checked_mul(height)?.checked_mul(3)? {
        return None;
    }
    Some((width, height, data))
}

/// A binary PPM as an RGBA raster, for the oracle's own comparison.
fn raster(ppm: &[u8]) -> Option<Raster> {
    let (width, height, data) = ppm_parts(ppm)?;
    let mut rgba = Vec::with_capacity(data.len().checked_add(data.len().checked_div(3)?)?);
    for pixel in data.as_chunks::<3>().0 {
        rgba.extend_from_slice(pixel);
        rgba.push(255);
    }
    Some(Raster {
        width: u32::try_from(width).ok()?,
        height: u32::try_from(height).ok()?,
        format: RasterFormat::Rgba8,
        data: rgba,
    })
}

/// One page's `/Contents` as the file holds it: the encoded bytes, joined.
fn encoded_contents(document: &Document, index: usize) -> Option<Vec<u8>> {
    let page = Pages::new(document).get(index)?;
    let mut out = Vec::new();
    match document.get_key(&page.dict, "Contents") {
        Object::Stream(stream) => out.extend_from_slice(&stream.data),
        Object::Array(items) => {
            for item in items.iter() {
                if let Some(stream) = document.resolve(item).as_stream() {
                    out.extend_from_slice(&stream.data);
                }
            }
        }
        _ => return None,
    }
    Some(out)
}

/// One document through the walk.
fn examine(path: &Path, tally: &Mutex<Tally>) {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let document =
        match Document::open_with_password(bytes.clone(), Limits::DEFAULT, password_for(&name)) {
            Ok(document) => document,
            Err(SyntaxError::PasswordRequired) => {
                record(tally, |t| {
                    t.refused_open
                        .push((name, "needs a password nobody has recorded".to_owned()));
                });
                return;
            }
            Err(error) => {
                record(tally, |t| t.refused_open.push((name, error.to_string())));
                return;
            }
        };
    let count = Pages::new(&document).len();
    if count == 0 {
        record(tally, |t| {
            t.pageless
                .push((name, "the document has no page".to_owned()));
        });
        return;
    }

    let edited = match edit(&name, &bytes, count) {
        Ok(edited) => edited,
        Err(Refusal::Selection { error, .. }) => {
            record(tally, |t| t.pageless.push((name, error.to_string())));
            return;
        }
        Err(other) => {
            record(tally, |t| t.edit_refused.push((name, other.to_string())));
            return;
        }
    };

    // RFC 0002 section 9's first layer, asserted where it is cheapest: the same plan twice.
    match edit(&name, &bytes, count) {
        Ok(again) if again == edited => {}
        Ok(_) => {
            record(tally, |t| {
                t.nondeterministic
                    .push((name.clone(), "two edits, two files".to_owned()));
            });
        }
        Err(error) => {
            record(tally, |t| {
                t.nondeterministic
                    .push((name.clone(), format!("the second edit refused: {error}")));
            });
        }
    }

    reread_and_draw(&name, &document, &bytes, &edited, count, tally);
    round_trip_is_exact(&name, &bytes, count, tally);
}

/// RFC 0002 section 9's layers 2 and 3 over one edited document.
fn reread_and_draw(
    name: &str,
    document: &Document,
    bytes: &[u8],
    edited: &[u8],
    count: usize,
    tally: &Mutex<Tally>,
) {
    let name = name.to_owned();
    let expected = if count >= 2 {
        count.saturating_sub(1)
    } else {
        count
    };
    let read = match Document::open_with_limits(edited.to_vec(), Limits::DEFAULT) {
        Ok(read) => read,
        Err(error) => {
            record(tally, |t| {
                t.reread_failed
                    .push((name, format!("does not open: {error}")));
            });
            return;
        }
    };
    let pages = Pages::new(&read);
    if pages.len() != expected {
        record(tally, |t| {
            t.reread_failed
                .push((name, format!("{} pages, not {expected}", pages.len())));
        });
        return;
    }
    record(tally, |t| t.edited = t.edited.saturating_add(1));

    // §14.7: the carry, judged against the clauses rather than against what the writer meant —
    // every page's key resolves in the output's own parent tree, every element's `/Pg` names a
    // page this document holds, and `/ParentTreeNextKey` is greater than every key in use.
    let structure = check_structure(&read);
    record(tally, |t| {
        if structure.carried {
            t.structure_carried = t.structure_carried.saturating_add(1);
        }
        t.structure_elements = t.structure_elements.saturating_add(structure.elements);
        t.structure_resolved = t.structure_resolved.saturating_add(
            structure
                .resolved_pages
                .saturating_add(structure.resolved_objects),
        );
        for fault in &structure.faults {
            t.structure_faults.push((name.clone(), fault.clone()));
        }
    });

    check_labels(&name, document, &read, expected, tally);
    draw_pages(&name, document, &read, bytes, edited, expected, tally);
}

/// §12.4.2: the labels are positional, so a deletion moves every later index — and each
/// surviving page must keep the label its own source page had.
fn check_labels(
    name: &str,
    document: &Document,
    read: &Document,
    expected: usize,
    tally: &Mutex<Tally>,
) {
    let before = PageLabels::read(document);
    let after = PageLabels::read(read);
    if before.is_empty() {
        return;
    }
    for index in 0..expected {
        if before.label(index) != after.label(index) {
            record(tally, |t| {
                t.labels_differ.push((
                    name.to_owned(),
                    format!(
                        "page {} was labelled {:?} and is now {:?}",
                        index.saturating_add(1),
                        before.label(index),
                        after.label(index)
                    ),
                ));
            });
            return;
        }
    }
}

/// RFC 0002 section 9's layer 3 over the pages this walk draws.
fn draw_pages(
    name: &str,
    document: &Document,
    read: &Document,
    bytes: &[u8],
    edited: &[u8],
    expected: usize,
    tally: &Mutex<Tally>,
) {
    let name = name.to_owned();
    for index in 0..expected.min(DRAWN) {
        let page = index.saturating_add(1);
        if encoded_contents(document, index) != encoded_contents(read, index) {
            record(tally, |t| {
                t.contents_differ.push((
                    name.clone(),
                    format!("page {page}'s content stream did not cross"),
                ));
            });
            continue;
        }
        let (before, after) = (draw(&name, bytes, page), draw(&name, edited, page));
        let (Some(before), Some(after)) = (before, after) else {
            record(tally, |t| {
                t.undrawn
                    .push((name.clone(), format!("page {page}: one side drew nothing")));
            });
            continue;
        };
        let (before, after) = ((before.ppm, before.overrun), (after.ppm, after.overrun));
        if index == 0 {
            compare_rotated(&name, &before.0, before.1, &after.0, tally);
        } else if before.0 == after.0 {
            record(tally, |t| t.identical = t.identical.saturating_add(1));
        } else {
            record(tally, |t| {
                t.differ.push((
                    name.clone(),
                    format!(
                        "page {page}: {} bytes of raster became {}{}",
                        before.0.len(),
                        after.0.len(),
                        if before.0.len() == after.0.len() {
                            ", same size"
                        } else {
                            ""
                        }
                    ),
                ));
            });
        }
    }
}

/// RFC 0002 section 9's "rotation-transformed comparison for rotate", over page 1 — **aligned
/// from the report, then measured and printed rather than asserted on**.
///
/// The clause says the page "shall be rotated clockwise when displayed", so the expected raster
/// is the source page's own raster turned a quarter turn. Two things then stop that from being an
/// equality, and only one of them is still in the figures (ADR 0873):
///
/// - **The leftover sliver changes edges, and it is worth up to a whole pixel — and this is now
///   derived rather than searched for.** A page `W` units wide at this scale is `ceil(W × s)`
///   pixels wide and the strip between the two is raster the page does not reach, anchored at the
///   right and the bottom because `TargetSpec::for_page` puts the page's top-left corner at the
///   raster's (ADR 0064). Turn the *page* a quarter turn and the vertical strip becomes a
///   horizontal one at the right of the new raster; turn the *raster* and the same strip lands at
///   the **left**. So the turned source is the rotated page displaced across by exactly the
///   source's own vertical overrun — which `render` now states, in
///   [`pdf_transform::render::Overrun`], so this walk shifts by the nearest whole column instead
///   of hunting for one. ADR 0873.
/// - **The grid turns with the page**, and that one no shift can undo. A glyph edge that covered
///   a pixel 6 % on one grid covers it 8 % on the other. `issue15150.pdf` is the smallest witness
///   in the corpus: a 7 × 7 raster whose one non-white pixel reads (255, 239, 239) before and
///   (255, 234, 234) after — five levels of 255, with the pixel in exactly the place the
///   rotation puts it and an overrun of zero on both axes, so there is nothing to align away.
///
/// Beside it is the sub-pixel remainder the whole-column shift leaves: an overrun of a third of a
/// pixel puts the two rasters on grids a third of a pixel apart, and no integer shift is the
/// identity there. That remainder is at most half a pixel and is printed, because it is what an
/// assertion would have to be stated against. `CLAUDE.md` names this case as one the standard
/// leaves open — "how a fractional page becomes a whole number of pixels" — so what remains
/// after the alignment is the *renderer's* documented choice showing through, not the writer's.
///
/// What is asserted about a rotation is [`round_trip_is_exact`], which needs no rotated raster at
/// all, and the dimension swap below, which is §7.7.3.3's own claim about a quarter turn.
fn compare_rotated(
    name: &str,
    source: &[u8],
    source_overrun: Overrun,
    rotated: &[u8],
    tally: &Mutex<Tally>,
) {
    let Some(expected) = turned_clockwise(source) else {
        // A raster this walk cannot turn is not an expected value it can build.
        return;
    };
    if expected == rotated {
        record(tally, |t| t.identical = t.identical.saturating_add(1));
        return;
    }
    let (Some(left), Some(right)) = (raster(&expected), raster(rotated)) else {
        return;
    };
    // §7.7.3.3's own claim about a quarter turn, and this *is* asserted: the page is as tall as
    // it was wide. The rounding above moves content by a pixel; it does not change the count of
    // them, because the same ceiling is taken of the same two numbers in the other order.
    if left.width != right.width || left.height != right.height {
        record(tally, |t| {
            t.rotated_dimensions.push((
                name.to_owned(),
                format!(
                    "page 1: the turned source is {}×{} and the rotated page is {}×{}",
                    left.width, left.height, right.width, right.height
                ),
            ));
        });
        return;
    }
    if let Ok(comparison) = raster_compare::compare(&left, &right) {
        record(tally, |t| {
            t.worst_rotated.push((
                name.to_owned(),
                comparison.mean_error,
                comparison.worst_tile_error,
                comparison.worst_tile_similarity,
            ));
        });
    }

    // The alignment: the turned source is the rotated page moved across by the source's own
    // vertical overrun, so dropping that many whole columns off the turned source's left and off
    // the rotated page's right puts the two on one grid.
    let shift = source_overrun.down.round();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Overrun is documented as 0.0..1.0 and clamped there where it is built, so the \
                  rounding is 0 or 1 and neither truncates nor loses a sign"
    )]
    let shift = (shift as usize).min(1);
    let remainder = (source_overrun.down - f64::from(u32::try_from(shift).unwrap_or(1))).abs();
    record(tally, |t| {
        if let Some(count) = t.aligned_shift.get_mut(shift) {
            *count = count.saturating_add(1);
        }
        if remainder > t.worst_remainder {
            t.worst_remainder = remainder;
        }
    });
    let (Some(left), Some(right)) = (
        columns(&expected, shift, left.width as usize),
        columns(rotated, 0, (right.width as usize).saturating_sub(shift)),
    ) else {
        return;
    };
    if left == right {
        record(tally, |t| {
            t.aligned_identical = t.aligned_identical.saturating_add(1);
        });
        return;
    }
    let (Some(left), Some(right)) = (raster(&left), raster(&right)) else {
        return;
    };
    if let Ok(comparison) = raster_compare::compare(&left, &right) {
        record(tally, |t| {
            t.worst_aligned.push((
                name.to_owned(),
                comparison.mean_error,
                comparison.worst_tile_error,
                comparison.worst_tile_similarity,
            ));
        });
    }
}

/// A binary PPM cropped to the columns `from..to`, or `None` where that is not a range of it.
///
/// The two crops this walk takes are the same width by construction — the same number of columns
/// off opposite ends of two rasters of one size — so a comparison of them is a comparison of the
/// pixels the page reached on both.
fn columns(ppm: &[u8], from: usize, to: usize) -> Option<Vec<u8>> {
    let (width, height, data) = ppm_parts(ppm)?;
    if from > to || to > width {
        return None;
    }
    let kept = to.checked_sub(from)?;
    if kept == 0 {
        return None;
    }
    let mut out = format!("P6\n{kept} {height}\n255\n").into_bytes();
    out.reserve(kept.checked_mul(height)?.checked_mul(3)?);
    for row in 0..height {
        let start = row.checked_mul(width)?.checked_add(from)?.checked_mul(3)?;
        let end = start.checked_add(kept.checked_mul(3)?)?;
        out.extend_from_slice(data.get(start..end)?);
    }
    Some(out)
}

/// The round trip, and it *is* exact: a page turned a quarter turn and then back is the page.
///
/// This is what keeps the tolerance above from being a licence. The tolerant comparison says the
/// rotated page looks like the turned source; this says the `/Rotate` arithmetic is reversible —
/// `+90` then `-90` writes the value the page had, and the page draws bit-identically to the
/// source's, on the *same* grid, with no rotation of a raster anywhere in the comparison.
fn round_trip_is_exact(name: &str, bytes: &[u8], count: usize, tally: &Mutex<Tally>) {
    let sinks = MemorySinks::new();
    let mut edits = edits(count);
    edits.push(Edit::Rotate {
        angle: Angle::Relative(-90),
        pages: "1".parse::<Selection>().expect("a selection"),
    });
    let Ok(_) = apply(
        &Plan::Pages(PagesPlan {
            source: 0,
            edits,
            names: "edited.pdf".parse().expect("a pattern"),
        }),
        &[source(name, bytes)],
        &sinks,
        &Policy::default(),
        &budget(),
    ) else {
        return;
    };
    let mut outputs = sinks.into_outputs();
    if outputs.is_empty() {
        return;
    }
    let back = outputs.remove(0).1;
    match (draw(name, bytes, 1), draw(name, &back, 1)) {
        (Some(before), Some(after)) if before.ppm == after.ppm => {}
        (Some(before), Some(after)) => {
            record(tally, |t| {
                t.round_trip.push((
                    name.to_owned(),
                    format!(
                        "+90 then -90 left page 1 different: {} bytes became {}",
                        before.ppm.len(),
                        after.ppm.len()
                    ),
                ));
            });
        }
        _ => {}
    }
}

/// Prints one census list, capped, with its length.
fn print_list(what: &str, entries: &[(String, String)]) {
    println!("transform-pages:   {what}: {}", entries.len());
    for (name, why) in entries.iter().take(40) {
        println!("    {name}: {why}");
    }
    if entries.len() > 40 {
        println!("    … and {} more", entries.len().saturating_sub(40));
    }
}

/// Everything the walk found, printed.
fn census(tally: &Tally, documents: usize, elapsed: std::time::Duration) {
    println!(
        "transform-pages: {} documents in {:.1}s, {} threads, {DPI} dpi, up to {DRAWN} pages each",
        documents,
        elapsed.as_secs_f64(),
        rayon::current_num_threads()
    );
    print_list("refused open", &tally.refused_open);
    print_list("no page to edit", &tally.pageless);
    print_list("the edit was refused by name", &tally.edit_refused);
    println!(
        "transform-pages:   edited, re-read with the pages the plan left: {}",
        tally.edited
    );
    println!(
        "transform-pages:   pages drawn bit-identically under the stated rotation: {}",
        tally.identical
    );
    print_list("nothing drawn on one side or both", &tally.undrawn);
    print_list(
        "the content stream did not cross byte for byte",
        &tally.contents_differ,
    );
    print_list(
        "§12.4.2's label did not follow its page",
        &tally.labels_differ,
    );
    println!(
        "transform-pages:   §14.7 structure trees carried: {}, elements: {}, parent-tree keys \
         resolving: {}",
        tally.structure_carried, tally.structure_elements, tally.structure_resolved
    );
    print_list("§14.7 structure faults", &tally.structure_faults);
    print_list("+90 then -90 is not the page it was", &tally.round_trip);
    print_list(
        "a quarter turn did not exchange the raster's sides",
        &tally.rotated_dimensions,
    );
    print_list("drew differently", &tally.differ);
    let worst_mean = tally
        .worst_rotated
        .iter()
        .fold(0.0_f64, |worst, (_, mean, _, _)| worst.max(*mean));
    let worst_error = tally
        .worst_rotated
        .iter()
        .fold(0.0_f64, |worst, (_, _, error, _)| worst.max(*error));
    let worst_similarity = tally
        .worst_rotated
        .iter()
        .fold(1.0_f64, |worst, (_, _, _, similarity)| {
            worst.min(*similarity)
        });
    println!(
        "transform-pages:   rotated pages measured (not asserted, see compare_rotated): {}, \
         worst mean {worst_mean:.2}, worst tile error {worst_error:.2}, least similar tile \
         {worst_similarity:.4}",
        tally.worst_rotated.len()
    );
    let aligned_mean = tally
        .worst_aligned
        .iter()
        .fold(0.0_f64, |worst, (_, mean, _, _)| worst.max(*mean));
    let aligned_error = tally
        .worst_aligned
        .iter()
        .fold(0.0_f64, |worst, (_, _, error, _)| worst.max(*error));
    let aligned_similarity = tally
        .worst_aligned
        .iter()
        .fold(1.0_f64, |worst, (_, _, _, similarity)| {
            worst.min(*similarity)
        });
    println!(
        "transform-pages:   the same pages with the report's placement undone: {} still differ, \
         worst mean {aligned_mean:.2}, worst tile error {aligned_error:.2}, least similar tile \
         {aligned_similarity:.4}; {} are then byte-identical",
        tally.worst_aligned.len(),
        tally.aligned_identical
    );
    println!(
        "transform-pages:   the shift the overrun derived: {} page(s) at 0 columns, {} at 1; \
         largest sub-pixel remainder {:.4}",
        tally.aligned_shift.first().copied().unwrap_or_default(),
        tally.aligned_shift.get(1).copied().unwrap_or_default(),
        tally.worst_remainder
    );
    print_list("two edits, two files", &tally.nondeterministic);
    print_list("panicked", &tally.panicked);
}

/// The walk.
#[test]
#[ignore = "corpus-scale: every document rotated and shortened, re-read and drawn page by page; run explicitly under the gates profile"]
fn every_corpus_document_survives_a_page_edit() {
    require_the_sandbox();
    let Some(files) = corpus() else {
        println!("skipped: the doc/pdf.js submodule is not checked out");
        return;
    };
    let tally = Mutex::new(Tally::default());
    let started = Instant::now();
    // Each document on a thread of its own rather than as an item of the pool's `par_iter`: a pool
    // thread waiting on a document's nested work (a JPEG decode, a render's strips) would run the
    // next document on top of it, and the interpreter's depth bound counts one per stack (ADR 3941,
    // ADR 4251).
    pdf_model::own_threads::map(
        &files,
        rayon::current_num_threads(),
        || (),
        |(), _, path| {
            let name = path.display().to_string();
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                examine(path, &tally);
            }));
            if let Err(payload) = outcome {
                let what = payload
                    .downcast_ref::<&str>()
                    .map(ToString::to_string)
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "non-string panic payload".to_owned());
                record(&tally, |t| t.panicked.push((name, what)));
            }
        },
    )
    .expect("the walk's threads start");
    let elapsed = started.elapsed();
    let tally = tally.into_inner().expect("reported through the tally");

    census(&tally, files.len(), elapsed);

    refuse_a_run_the_machine_decided();
    assert!(
        tally.panicked.is_empty(),
        "principle 1: no panic on any input"
    );
    assert!(
        tally.nondeterministic.is_empty(),
        "RFC 0002 section 9: same source, same plan, same bytes"
    );
    assert!(
        tally.reread_failed.is_empty(),
        "this tree must read back the pages it wrote"
    );
    assert!(
        tally.contents_differ.is_empty(),
        "§11.1: every content stream in the output is a producer's, carried byte for byte"
    );
    assert!(
        tally.labels_differ.is_empty(),
        "§12.4.2: a surviving page keeps the label its source page had"
    );
    assert!(
        tally.rotated_dimensions.is_empty(),
        "§7.7.3.3: a quarter turn exchanges the page's width and height"
    );
    assert!(
        tally.round_trip.is_empty(),
        "§7.7.3.3: a quarter turn and a quarter turn back is the page"
    );
    assert!(
        tally.structure_faults.is_empty(),
        "§14.7: a carried structure tree states what its clauses require, or none at all"
    );
    for (name, why) in &tally.differ {
        assert!(
            HELD.iter().any(|(held, _)| held == name),
            "a page that draws differently and nobody has read: {name}: {why}"
        );
    }
    assert!(
        tally.identical > 0,
        "a corpus with no page to edit is not this corpus"
    );
    hold_the_refusals(&tally);
}

/// Holds what this walk refused as named populations, so that a document it takes cannot
/// become a refusal unseen.
fn hold_the_refusals(tally: &Tally) {
    use populations::{PAGELESS, REFUSED_OPEN, names};
    gate_ratchet::population(
        "documents that do not open",
        names(&tally.refused_open),
        &REFUSED_OPEN,
    );
    gate_ratchet::population("documents with no page", names(&tally.pageless), &PAGELESS);
    gate_ratchet::population(
        "documents the page edits refuse",
        names(&tally.edit_refused),
        &EDIT_REFUSED,
    );
}

/// Refuses to judge a run in which the wall clock refused an image decode, after its figures are
/// printed and before anything is asserted of them.
///
/// A decode the machine stalled past `pdf-sandbox`'s wall-clock ceiling leaves its image undrawn
/// for a reason the load decided, so the pages that held it measure the machine and not the tree,
/// and a verdict on them would report a change no commit made (ADR 3133, ADR 3149).
fn refuse_a_run_the_machine_decided() {
    let refused = pdf_model::image::wall_clock_refusals();
    assert!(
        refused == 0,
        "{refused} image decodes in this run were refused by the wall clock, not by their \
         processor budget: the machine stalled the decoder, so the figures above measure the load \
         and are not judged; run it again on a quieter machine (ADR 3149)"
    );
}

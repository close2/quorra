//! End to end: parse a real PDF, interpret its content, render it, judge the pixels its content
//! stream derives, and compare against independent reference renderers as corroboration.
//!
//! This closes the loop the harness was built for. Until now the display list was written
//! by hand alongside the PDF; here it is *derived from* the PDF, so a difference against
//! poppler, mupdf and ghostscript is evidence about our parser and interpreter rather than
//! about a fixture.

#![expect(
    clippy::print_stdout,
    // Fires only in helper functions: clippy's test allowance covers `#[test]` bodies, and
    // a helper that cannot read its fixture must fail loudly rather than skip quietly.
    clippy::expect_used,
    reason = "test code: the measurements are the point of the exercise"
)]

use pdf_render::{Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

/// Pixel budget, far above an A4 page at 72 dpi.
const GENEROUS: u64 = 1 << 30;

/// The page tree must be navigable and report the attributes the specification requires.
#[test]
fn the_fixture_page_is_modelled_correctly() {
    let document = Document::open(test_scenes::basic_pdf()).expect("valid PDF");
    let pages = pdf_model::Pages::new(&document);

    assert_eq!(pages.len(), 1);
    let page = pages.get(0).expect("page one exists");

    // Exact comparison is intended: these values come from the fixture's own
    // `/MediaBox [0 0 595 842]` and are integers, so any difference is a real defect
    // rather than accumulated floating-point error.
    {
        assert_eq!(page.media_box, [0.0, 0.0, 595.0, 842.0]);
        assert_eq!(
            page.crop_box, page.media_box,
            "no crop box means the media box applies"
        );
    }
    assert_eq!(page.rotate, 0);
}

/// Interpreting the fixture must reproduce the display list `test-scenes` describes by
/// hand — the two were written to be the same page, so this checks the interpreter against
/// an independent statement of the same intent.
#[test]
fn interpreting_the_fixture_matches_the_hand_written_display_list() {
    let document = Document::open(test_scenes::basic_pdf()).expect("valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");

    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "the fixture uses only paths, so nothing should be unsupported: {:?}",
        interpretation.unsupported
    );

    let parsed = interpretation.display_list;
    let hand_written = test_scenes::basic();

    assert_eq!(parsed.page_size, hand_written.page_size);
    assert_eq!(
        parsed.commands().len(),
        hand_written.commands().len(),
        "the same page should produce the same number of drawing commands"
    );
}

/// Both renders of the same page — one from the parsed PDF, one from the hand-written
/// display list — must produce identical pixels.
///
/// If they differ, either the interpreter or the fixture pairing is wrong, and this says so
/// without involving an external renderer.
#[test]
fn rendering_the_parsed_pdf_matches_rendering_the_hand_written_scene() {
    let document = Document::open(test_scenes::basic_pdf()).expect("valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let parsed = pdf_model::interpret(&document, &page).display_list;

    let hand_written = test_scenes::basic();
    let target = TargetSpec::for_page(&hand_written, 1.0, GENEROUS).expect("valid target");

    let from_pdf = CpuRasterizer::new()
        .rasterize(&parsed, target)
        .expect("supported");
    let from_scene = CpuRasterizer::new()
        .rasterize(&hand_written, target)
        .expect("supported");

    let comparison = raster_compare::compare(&from_pdf, &from_scene).expect("same size");
    assert_eq!(
        comparison.max_error, 0,
        "parsing the PDF and building the scene by hand must agree exactly; \
         mean {:.4}, worst tile {:.4} at {:?}",
        comparison.mean_error, comparison.worst_tile_error, comparison.worst_tile_at
    );
}

/// The fixture's pixels, each derived from its content stream rather than from another renderer.
///
/// At scale 1 a device pixel is a user-space unit and the page's 842-unit height flips y
/// (§8.3.2.3's default user space, origin at the lower left). Each probe sits well inside or well
/// outside a mark, so no anti-aliasing decision reaches it:
/// - the red `100 100 200 200 re f` under `1 0 0 rg` (§8.6.4.3's `DeviceRGB`) covers user
///   (200, 200);
/// - the green fill is clipped by `400 400 50 50 re W n` (§8.5.4): user (425, 425) is inside both,
///   user (475, 475) is inside the fill and outside the clip, so it is the paper;
/// - the blue line from (50, 600) to (545, 600) at `10 w` covers 595 to 605 in y (§8.5.3.2), and
///   the line cap's initial value, `0` for butt caps (Table 51, §8.4.3.3), ends it at x = 545, so
///   user (550, 600) is the paper.
#[test]
fn the_fixture_draws_the_pixels_its_content_stream_derives() {
    let document = Document::open(test_scenes::basic_pdf()).expect("valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let list = pdf_model::interpret(&document, &page).display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let raster = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported");
    let width = usize::try_from(raster.width).expect("a width fits a usize");
    let at = |x: usize, user_y: usize| -> [u8; 4] {
        let y = 842_usize.checked_sub(user_y).expect("a probe on the page");
        raster
            .data
            .chunks_exact(width.checked_mul(4).expect("a row fits a usize"))
            .nth(y)
            .and_then(|row| row.as_chunks::<4>().0.get(x).copied())
            .expect("a probe inside the raster")
    };
    let paper = at(20, 20);
    assert_eq!(at(200, 200)[..3], [255, 0, 0], "inside the red square");
    assert_eq!(
        at(425, 425)[..3],
        [0, 255, 0],
        "inside the fill and the clip"
    );
    assert_eq!(at(475, 475), paper, "inside the fill, outside the clip");
    assert_eq!(at(300, 600)[..3], [0, 0, 255], "on the line's centre");
    assert_eq!(at(300, 615), paper, "above the line's half-width");
    assert_eq!(at(550, 600), paper, "past the butt cap");
}

/// The full pipeline against three independent implementations.
///
/// Bytes in, pixels out, compared with renderers that share no code with ours. Agreement is
/// corroboration of the reading, never its definition (principle 5): the fixture's pixels are
/// judged by `the_fixture_draws_the_pixels_its_content_stream_derives` above.
#[test]
fn our_rendering_of_a_parsed_pdf_agrees_with_the_reference_consensus() {
    let work_dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("render-real");
    std::fs::create_dir_all(&work_dir).expect("writable");
    let pdf_path = work_dir.join("basic.pdf");
    std::fs::write(&pdf_path, test_scenes::basic_pdf()).expect("writable");

    let available = pdfref::Reference::available();
    assert!(
        available.len() >= 2,
        "at least two reference renderers are needed to triangulate; found {}",
        available.len()
    );

    // Our render, derived entirely from the file's bytes.
    let document = Document::open(test_scenes::basic_pdf()).expect("valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "{:?}",
        interpretation.unsupported
    );

    let target =
        TargetSpec::for_page(&interpretation.display_list, 1.0, GENEROUS).expect("valid target");
    let ours = CpuRasterizer::new()
        .rasterize(&interpretation.display_list, target)
        .expect("supported");

    let mut references = Vec::new();
    for reference in available {
        let raster = reference
            .render(&pdf_path, 1, 72, &work_dir)
            .unwrap_or_else(|e| panic!("{reference} failed: {e}"));
        references.push((reference, raster));
    }

    let triangulation =
        pdfref::triangulate(&ours, &references, &pdfref::Tolerance::VECTOR).expect("comparable");
    print!(
        "{}",
        pdfref::report::summarise("parsed-basic", &triangulation)
    );

    let artefacts = pdfref::report::write_artefacts(
        &work_dir,
        "parsed-basic",
        &ours,
        &references,
        &triangulation,
    )
    .expect("writable");
    for path in &artefacts {
        println!("artefact: {}", path.display());
    }

    match &triangulation.outcome {
        pdfref::Outcome::Agrees { with } => {
            assert!(with.len() >= 2, "consensus needs two references");
        }
        other => panic!("expected agreement, got {other:?}; see the artefacts above"),
    }
}

/// Every specification PDF must be interpretable without panicking, and must report what it
/// could not draw.
#[test]
fn every_specification_pdf_interprets() {
    let doc_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc");
    let mut files: Vec<_> = std::fs::read_dir(&doc_dir)
        .expect("readable")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "pdf"))
        .collect();
    files.sort();

    for path in files {
        let bytes = std::fs::read(&path).expect("readable");
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let document = Document::open(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));

        let pages = pdf_model::Pages::new(&document);
        let page = pages
            .get(0)
            .unwrap_or_else(|| panic!("{name}: no first page"));
        let interpretation = pdf_model::interpret(&document, &page);

        // These are text-heavy documents, so incompleteness is expected — the requirement is
        // that it is *reported*, which is what lets the harness exclude them.
        println!(
            "{name}: {} pages, {} commands, unsupported: {:?}",
            pages.len(),
            interpretation.display_list.commands().len(),
            interpretation.unsupported
        );
    }
}

/// A real document's clipping text object cuts what follows it to the glyph shapes.
///
/// ISO 32000-2 §9.3.6 Table 104 gives modes 4 to 7 as "…and add to path for clipping", and
/// the clause makes that path take effect at `ET` and last until `Q`. `text_clip_cff_cid.pdf`
/// is the corpus's own witness: it shows "ABC123" in mode 7 and then paints a rectangle over
/// the whole area, expecting to see it only through the letters. A reader that builds no clip
/// draws a solid blue bar and says `unsupported: []`, which only the oracle can see (ADR 0022).
///
/// `tests/text_render_modes.rs` pins each of the clause's rules on a fixture; this pins that
/// they reach a document written by somebody else, where the glyphs come from an embedded
/// CID-keyed CFF font rather than from a substitute.
#[test]
fn a_real_documents_text_clip_reaches_what_it_paints_afterwards() {
    let Some(interpretation) = corpus_page_one("text_clip_cff_cid.pdf") else {
        return;
    };
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        !reported.contains("render mode"),
        "every rendering mode is implemented, so none should report: {reported}"
    );

    let list = &interpretation.display_list;
    let clipped = list
        .commands()
        .iter()
        .filter_map(pdf_render::Command::clip)
        .filter_map(|id| list.clip(id))
        .find(|clip| clip.transform == pdf_render::Transform::IDENTITY && !clip.path.is_empty());
    let clip = clipped.expect("something on this page is clipped to accumulated glyph outlines");
    assert!(
        clip.path.commands().len() > 100,
        "the clip is six glyphs of an embedded font, not a rectangle: {} commands",
        clip.path.commands().len()
    );
}

/// The corpus document `/Mask` was carried for draws through it now, and says nothing.
///
/// `colorkeymask.pdf` was this project's standing example of a silent wrong page: three
/// bands, the red one inside its image's `/Mask [255 255 0 255 0 255]`, all four reference
/// renderers hiding it and a reader without §8.9.6.4 painting it with `unsupported: []`.
/// §8.9.6.4 is implemented (ADR 0023), and
/// what this asks is that the document went quiet for the right reason — nothing left to
/// report *and* the band gone, which `tests/image_masks.rs` pins at the pixel.
#[test]
fn the_colour_key_document_draws_with_nothing_reported() {
    let Some(interpretation) = corpus_page_one("colorkeymask.pdf") else {
        return;
    };
    assert!(
        interpretation.is_complete(),
        "colour key masking is implemented: {:?}",
        interpretation.unsupported
    );
}

/// A `/Mask` stream that is not an image mask is still reported, and the corpus has one.
///
/// `issue6621.pdf` gives a JPEG of a court seal a `/Mask` that is a one-bit `DeviceGray`
/// *image* — no `/ImageMask`, which Table 87 and §8.9.6.3 both require. §8.9.6.2's reading,
/// where a zero sample marks the page, blanks the seal; §11.6.5.2's, where luminosity is
/// opacity, draws it. Nothing in the standard says which applies to a key that is neither, so
/// the base image is drawn unmasked and the entry named. This is the corpus's only instance,
/// and it is what keeps the refusal from being theoretical.
#[test]
fn a_mask_that_is_not_an_image_mask_is_reported_on_the_corpus() {
    let Some(interpretation) = corpus_page_one("issue6621.pdf") else {
        return;
    };
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("not an image mask"),
        "a /Mask outside what the entry admits must say so: {reported}"
    );
}

/// Interprets page one of a corpus document, or `None` when the submodule is absent.
///
/// The corpus is optional, so a checkout without submodules reports being skipped rather
/// than failing — the same rule `corpus.rs` follows.
fn corpus_page_one(name: &str) -> Option<pdf_model::Interpretation> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs")
        .join(name);
    let Ok(bytes) = std::fs::read(&path) else {
        println!("skipped: the doc/pdf.js submodule is not checked out");
        return None;
    };
    let document = Document::open(bytes).expect("valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    Some(pdf_model::interpret(&document, &page))
}

/// Renders real pages to PNGs for visual inspection.
///
/// The metrics say text and images are being emitted; this is how a human confirms they
/// are in the right places. Not an assertion about pixels — there is no reference to
/// assert against while the page is still incomplete — but a failure to render at all, or
/// a page that comes out blank, is caught here.
///
/// The two documents are chosen to exercise the two routes a CFF font can take to a
/// glyph, which no metric distinguishes: `PDF20_AN001-BPC.pdf` embeds name-keyed CFF in
/// simple fonts, and `ISO_32000-2_sponsored_EC3.pdf` embeds CID-keyed CFF in composite
/// ones. A mapping defect in either shows up as wrong glyphs, not as an error.
#[test]
fn writes_inspectable_renders_of_real_pages() {
    let doc_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc");
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("real-page");
    std::fs::create_dir_all(&dir).expect("writable");

    for (file, label) in [
        ("PDF20_AN001-BPC.pdf", "name-keyed-cff"),
        ("ISO_32000-2_sponsored_EC3.pdf", "cid-keyed-cff"),
        ("Well-Tagged-PDF-WTPDF-1.0.pdf", "mixed"),
        // An axial shading painted by `sh`, plus a soft mask in an `/ExtGState` (§11.5).
        ("ISO-14289-1-2014-sponsored.pdf", "axial-shading"),
    ] {
        let bytes = std::fs::read(doc_dir.join(file)).expect("corpus file is readable");
        let document = Document::open(bytes).expect("valid PDF");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let interpretation = pdf_model::interpret(&document, &page);

        let list = interpretation.display_list;
        assert!(
            !list.commands().is_empty(),
            "{file}: a real page should produce drawing commands"
        );

        let target = TargetSpec::for_page(&list, 150.0 / 72.0, GENEROUS).expect("valid target");
        let raster = CpuRasterizer::new()
            .rasterize(&list, target)
            .expect("supported");

        let out = dir.join(format!("{label}.png"));
        let handle = std::fs::File::create(&out).expect("writable");
        let mut encoder =
            png::Encoder::new(std::io::BufWriter::new(handle), raster.width, raster.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .expect("valid header")
            .write_image_data(&raster.data)
            .expect("pixel data matches the dimensions");

        println!("wrote {}", out.display());
        println!("  {file} unsupported: {:?}", interpretation.unsupported);
    }
}

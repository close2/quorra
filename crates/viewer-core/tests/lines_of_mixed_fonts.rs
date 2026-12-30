//! What a screen reader is told is one line is what stands on one baseline, with the raised and
//! lowered marks beside it (ADR 11418).
//!
//! ISO 32000-2 defines no line of a page. What it does define is where a glyph stands: §9.2.4's
//! glyph origin, which §9.4.4's text rendering matrix puts on the baseline whatever the font
//! reaches below it, and §9.3.7's rise off it. Each page below is made from those positions, and
//! the lines expected of it follow from them.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "small fixed fixtures whose failure must be loud, and exact xref offsets"
)]
use std::fmt::Write as _;

use pdf_render::Rasterizer;
use viewer_core::{Answer, Command, DocumentId, Event, Query, Rendered, Viewer};

/// The lines of a page whose one paragraph draws `content`.
///
/// `/F1` is Helvetica without a descriptor, so its reach is the standard font's own. `/F2` states
/// a reach far shallower and `/F3` one far deeper, so two boxes on one baseline have feet that
/// stand apart.
fn lines(content: &str) -> Vec<String> {
    let content = format!("/P << /MCID 0 >> BDC BT {content} ET EMC");
    let stated = |name: &str, descriptor: u32| {
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /{name} /FirstChar 32 /LastChar 32 \
             /Widths [278] /FontDescriptor {descriptor} 0 R /Encoding /WinAnsiEncoding >>"
        )
    };
    let descriptor = |name: &str, ascent: i32, descent: i32| {
        format!(
            "<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [0 {descent} 600 \
             {ascent}] /ItalicAngle 0 /Ascent {ascent} /Descent {descent} /CapHeight 700 /StemV 80 \
             /MissingWidth 500 >>"
        )
    };
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 100] /StructParents 0 /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R /F2 9 0 R /F3 11 0 R >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /StructTreeRoot /K 7 0 R /ParentTree 8 0 R >>".to_owned(),
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        "<< /Nums [0 [7 0 R]] >>".to_owned(),
        stated("Shallow", 10),
        descriptor("Shallow", 800, -50),
        stated("Deep", 12),
        descriptor("Deep", 900, -400),
    ];
    let mut bytes = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(bytes.len());
        let _ = write!(bytes, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref_at = bytes.len();
    let size = offsets.len() + 1;
    let _ = writeln!(bytes, "xref\n0 {size}");
    bytes.push_str("0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(bytes, "{offset:010} 00000 n ");
    }
    let _ = write!(
        bytes,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    read(bytes.into_bytes())
}

/// The text of every line of the document's page, drawn on the processor.
fn read(bytes: Vec<u8>) -> Vec<String> {
    let mut viewer = Viewer::new(800, 600, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = events
        .iter()
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request),
            _ => None,
        })
        .expect("the page asks to be drawn");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&request.list, request.target)
        .expect("the CPU draws the page");
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: Rendered::Raster(raster),
        })
        .for_each(drop);
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("an open document answers the accessibility tree");
    };
    pages
        .into_iter()
        .flat_map(|page| page.nodes)
        .flat_map(|node| node.lines)
        .map(|line| line.text)
        .collect()
}

/// Three fonts at one size and one font at two sizes, each shown on where the last one ended:
/// nothing but `Tf` stands between them, so they are on one baseline, and the feet of their boxes
/// are 5 to 40 hundredths of an em apart.
#[test]
fn words_in_other_fonts_and_sizes_on_one_baseline_are_one_line() {
    assert_eq!(
        lines(
            "/F1 10 Tf 20 50 Td (in ) Tj /F2 10 Tf (one ) Tj /F3 10 Tf (li) Tj /F1 10 Tf (ne) Tj"
        ),
        ["in one line"]
    );
    assert_eq!(
        lines("/F1 12 Tf 20 50 Td (XYZ) Tj /F1 8 Tf (src) Tj /F1 12 Tf ( is) Tj"),
        ["XYZsrc is"]
    );
}

/// §9.3.7's rise moves a mark off the baseline and leaves it in its line: a footnote's number, an
/// exponent and an index, each set smaller than the words it stands beside.
#[test]
fn a_raised_or_lowered_mark_is_in_its_line() {
    assert_eq!(
        lines(
            "/F1 10 Tf 20 50 Td (Smith) Tj /F1 6 Tf 4 Ts (1) Tj /F1 10 Tf 0 Ts ( and x) Tj \
             /F2 6 Tf -2 Ts (0) Tj /F1 10 Tf 0 Ts ( end) Tj"
        ),
        ["Smith1 and x0 end"]
    );
}

/// What stands lower without being a mark beside its word is a line of its own: a small line under
/// a word, a small letter set right under another as a limit is, and words of one size on two
/// baselines.
#[test]
fn what_stands_under_a_word_or_in_its_own_size_is_a_line_of_its_own() {
    assert_eq!(
        lines("/F1 10 Tf 20 50 Td (ab) Tj /F1 6 Tf 1 0 0 1 20 42 Tm (cd) Tj"),
        ["ab", "cd"]
    );
    assert_eq!(
        lines("/F1 10 Tf 20 50 Td (M) Tj /F1 6 Tf 1 0 0 1 23 46 Tm (n) Tj"),
        ["M", "n"]
    );
    assert_eq!(
        lines("/F1 10 Tf 20 50 Td (ab) Tj 4 Ts (cd) Tj"),
        ["ab", "cd"]
    );
}

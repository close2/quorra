//! What every verb says of a source that had to be mended (ADR 11065): the clauses are ISO
//! 32000-2 §7.5.4's table, §7.5.5's end of a file and §7.3.8.1's `endstream`, and what is
//! expected of each is read off how the file below was cut.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and its \
              offsets are counted over a file built here"
)]

use std::fmt::Write as _;

use pdf_syntax::serialize::{ObjectStreams, Streams};
use pdf_transform::merge::{Input, MergePlan};
use pdf_transform::optimize::OptimizePlan;
use pdf_transform::pages::PagesPlan;
use pdf_transform::render::{ImageFormat, RenderPlan, Sizing};
use pdf_transform::split::{Pieces, SplitPlan};
use pdf_transform::{Budget, Exit, MemorySinks, Plan, Policy, Report, Source, apply};

/// Three pages, each with its own content, and a font program that is the file's last object.
fn whole() -> Vec<u8> {
    let program = "0".repeat(600);
    let page = |content: usize| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents {content} 0 R \
             /Resources << /Font << /F 9 0 R >> >> >>"
        )
    };
    let content = "<< /Length 5 >>\nstream\nq Q n\nendstream";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        page(6),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> /Contents 7 0 R >>"
            .to_owned(),
        page(8),
        content.to_owned(),
        content.to_owned(),
        content.to_owned(),
        "<< /Type /Font /Subtype /TrueType /BaseFont /AAAA /FirstChar 32 /LastChar 32 \
         /Widths [500] /FontDescriptor 10 0 R >>"
            .to_owned(),
        "<< /Type /FontDescriptor /FontName /AAAA /Flags 32 /FontBBox [0 0 1 1] /ItalicAngle 0 \
         /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /FontFile2 11 0 R >>"
            .to_owned(),
        format!("<< /Length 600 /Length1 600 >>\nstream\n{program}\nendstream"),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (at, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", at + 1);
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R /ID [<01> <02>] >>\nstartxref\n{xref}\n%%EOF\n",
        offsets.len() + 1
    );
    out.into_bytes()
}

/// The file, cut in the middle of its last stream.
fn cut_in_the_font() -> Vec<u8> {
    let mut bytes = whole();
    let at = bytes
        .windows(4)
        .position(|window| window == b"0000")
        .expect("the program's bytes");
    bytes.truncate(at + 300);
    bytes
}

/// The file, cut before the content of page 3.
fn cut_before_a_page_s_content() -> Vec<u8> {
    let mut bytes = whole();
    let at = bytes
        .windows(8)
        .position(|window| window == b"\n8 0 obj")
        .expect("object 8");
    bytes.truncate(at + 1);
    bytes
}

/// Runs one verb over one source.
fn run(plan: &Plan, bytes: &[u8]) -> Report {
    apply(
        plan,
        &[Source::new(bytes.to_vec())],
        &MemorySinks::new(),
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the verb writes")
}

/// Every verb that writes a document out of whole pages, over the one source.
fn verbs() -> Vec<(&'static str, Plan)> {
    let all = || "1-end".parse().expect("a selection");
    let names = |name: &str| name.parse().expect("a pattern");
    vec![
        (
            "split",
            Plan::Split(SplitPlan {
                source: 0,
                pages: all(),
                pieces: Pieces::EachPage,
                names: names("%d.pdf"),
            }),
        ),
        (
            "merge",
            Plan::Merge(MergePlan {
                inputs: vec![Input {
                    source: 0,
                    pages: all(),
                }],
                collate: false,
                information: Vec::new(),
                names: names("out.pdf"),
            }),
        ),
        (
            "pages",
            Plan::Pages(PagesPlan {
                source: 0,
                edits: Vec::new(),
                names: names("out.pdf"),
            }),
        ),
        (
            "optimize",
            Plan::Optimize(OptimizePlan {
                source: 0,
                names: names("out.pdf"),
                prune: true,
                object_streams: ObjectStreams::DEFAULT,
                streams: Streams::DEFAULT,
                linearize: false,
                images: None,
            }),
        ),
        (
            "render",
            Plan::Render(RenderPlan {
                source: 0,
                pages: all(),
                size: Sizing::Dpi(72.0),
                format: ImageFormat::Ppm,
                page_box: None,
                annotations: true,
                names: names("%d.ppm"),
                strips: None,
            }),
        ),
    ]
}

/// The warnings that say one thing.
fn saying<'a>(report: &'a Report, what: &str) -> Vec<&'a str> {
    report
        .warnings
        .iter()
        .map(|warning| warning.detail.as_str())
        .filter(|detail| detail.contains(what))
        .collect()
}

#[test]
fn every_verb_says_a_cut_file_was_mended_and_what_it_lost() {
    let bytes = cut_in_the_font();
    for (verb, plan) in verbs() {
        let report = run(&plan, &bytes);
        assert_eq!(report.exit(false, false), Exit::Warnings, "{verb}");
        for said in [
            "cut short after",
            // Pages 1 and 3 name the font; page 2 does not.
            "1 font is incomplete (pages 1, 3)",
            "replaced by a scan for object headers",
            "no endstream keyword was read without one (ISO 32000-2 §7.3.8.1): object 11",
        ] {
            assert_eq!(saying(&report, said).len(), 1, "{verb}: {said}: {report:?}");
        }
    }
}

#[test]
fn a_page_whose_content_was_cut_away_is_named() {
    let report = run(&verbs().remove(0).1, &cut_before_a_page_s_content());
    assert_eq!(
        saying(&report, "content is not in the file"),
        ["1 part of a page's content is not in the file (page 3)"],
        "{report:?}"
    );
    assert_eq!(
        saying(&report, "font is not in the file"),
        ["1 font is not in the file (pages 1, 3)"],
        "{report:?}"
    );
}

/// A whole file is not said to be mended, and neither is one whose reference to an object it does
/// not hold is §7.3.10's null and nothing else.
#[test]
fn a_whole_file_is_mended_nowhere() {
    let whole = whole();
    let dangling = String::from_utf8(whole.clone())
        .expect("ASCII")
        .replace("/Resources << >>", "/Metadata 99 0 R");
    assert_eq!(dangling.len(), whole.len(), "the offsets hold");
    for bytes in [whole, dangling.into_bytes()] {
        for (verb, plan) in verbs() {
            let report = run(&plan, &bytes);
            for said in ["mended", "cut short", "not in the file", "incomplete"] {
                assert_eq!(saying(&report, said), [""; 0], "{verb}");
            }
        }
    }
}

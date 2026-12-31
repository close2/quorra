//! What a person at a window asked to have blacked out, carried out as one new file: the content under
//! the marks gone (ISO 32000-2 §12.5.6.23), its colour painted there, and an account of what went, what
//! could not go and where the same words still stand (ADRs 11450 and 11452).

#![expect(clippy::expect_used, reason = "test code")]

use std::fmt::Write as _;

use pdf_transform::redact::{Account, BlackOutPlan, Obstacle, OnRefusal, RedactPlan, Where};
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Report, Source, apply};

/// Two pages of 200 by 200 with the contents given, the annotations of the first, and `info` as the
/// file's title.
fn file(first: &str, second: &str, annotations: &str, info: &str) -> Vec<u8> {
    let page = |content: usize, annotations: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents {content} 0 R \
             /Resources << /Font << /F1 7 0 R >> >> /Annots [{annotations}] >>"
        )
    };
    let stream = |content: &str| {
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        page(5, annotations),
        page(6, ""),
        stream(first),
        stream(second),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Title ({info}) >>"),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (object, number) in objects.iter().zip(1..) {
        offsets.push(out.len());
        write!(out, "{number} 0 obj\n{object}\nendobj\n").expect("a string takes it");
    }
    let table = out.len();
    write!(out, "xref\n0 9\n0000000000 65535 f \n").expect("the same");
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ").expect("the same");
    }
    write!(
        out,
        "trailer\n<< /Size 9 /Root 1 0 R /Info 8 0 R >>\nstartxref\n{table}\n%%EOF\n"
    )
    .expect("the same");
    out.into_bytes()
}

/// A mark round the word at `20, 100`, with `more` in its dictionary.
fn mark(more: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Redact /Rect [18 95 82 112] \
         /QuadPoints [18 112 82 112 18 95 82 95] {more} >>"
    )
}

/// The marks of `bytes` carried out, and what was written.
fn blacked_out(bytes: Vec<u8>) -> (Report, Vec<(String, Vec<u8>)>) {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::BlackOut(BlackOutPlan {
            redaction: RedactPlan {
                source: 0,
                names: "out.pdf".parse().expect("a pattern"),
                image_samples: None,
                on_refusal: OnRefusal::WriteNothing,
            },
        }),
        &[Source::new(bytes)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("it runs");
    (report, sinks.into_outputs())
}

fn account(report: &Report) -> &Account {
    report.redaction.as_ref().expect("an account")
}

const MARKED: &str = "BT /F1 16 Tf 20 100 Td (Miller) Tj 0 60 Td (Dear) Tj ET";

fn holds(bytes: &[u8], what: &str) -> bool {
    bytes
        .windows(what.len())
        .any(|part| part == what.as_bytes())
}

/// Table 195: `/IC` is "used to fill the redacted region after the affected content has been removed". A
/// mark without one was shown to the person in black, and that is what they get (ADR 11450).
#[test]
fn the_place_is_painted_in_the_mark_s_colour() {
    for (stated, painted) in [
        ("/IC [0 0 0]", "q 0 0 0 rg"),
        ("/IC [1 1 1]", "q 1 1 1 rg"),
        ("", "q 0 0 0 rg"),
    ] {
        let (report, mut outputs) = blacked_out(file(MARKED, "", &mark(stated), "a letter"));
        let (_, out) = outputs.pop().expect("a file");
        assert!(!holds(&out, "Miller"), "{stated}: the word is gone");
        assert!(holds(&out, "Dear"), "{stated}: the other word is not");
        assert!(holds(&out, painted), "{stated}: {painted}");
        assert!(holds(&out, "18 95 64 17 re"), "{stated}: over the mark");
        assert!(report.departures.is_empty(), "{:?}", report.departures);
    }
}

#[test]
fn what_went_is_counted_and_what_was_looked_for_is_nowhere() {
    let (report, _) = blacked_out(file(MARKED, "", &mark(""), "a letter"));
    let account = account(&report);
    let [page] = account.taken.as_slice() else {
        panic!("one page: {:?}", account.taken);
    };
    assert_eq!((page.page, page.places, page.letters), (1, 1, 6));
    assert_eq!(account.sought, Some(1));
    assert!(account.still.is_empty(), "{:?}", account.still);
    assert_eq!(account.unread, 0);
}

/// The same word on a page nobody marked, and in the title, stays: a person marks what goes. It is said.
#[test]
fn a_word_that_stands_elsewhere_is_named_with_its_place() {
    let bytes = file(
        MARKED,
        "BT /F1 16 Tf 20 100 Td (miller again) Tj ET",
        &mark(""),
        "To Miller",
    );
    let (report, outputs) = blacked_out(bytes);
    assert_eq!(
        outputs.len(),
        1,
        "what was marked is gone, so the file is written"
    );
    let still = &account(&report).still;
    let places: Vec<Where> = still.iter().map(|still| still.place).collect();
    assert_eq!(places, [Where::Page(2), Where::Details]);
    assert!(
        still.iter().all(|still| still.words == ["Miller"]),
        "{still:?}"
    );
}

/// Text that clips what follows it cannot be cut out for certain (§9.3.6), so nothing is written and the
/// page is named.
#[test]
fn a_page_that_cannot_be_emptied_is_named_and_nothing_is_written() {
    let clipping = "BT /F1 16 Tf 7 Tr 20 100 Td (Miller) Tj ET 0 0 200 200 re f";
    let (report, outputs) = blacked_out(file(clipping, "", &mark(""), "a letter"));
    assert!(outputs.is_empty(), "no file");
    assert_eq!(account(&report).kept, [(1, Obstacle::Letters)]);
}

/// A mark whose edges are exactly those of its word's letters touches the letters beside it, on its line
/// and on the lines above and below. A touch takes nothing, and the letters after the gap, which are
/// placed again, are not taken for something left behind.
#[test]
fn a_mark_that_touches_its_neighbours_is_carried_out() {
    for size in ["7.3", "12", "16.1"] {
        let content =
            format!("BT /F1 {size} Tf {size} TL 13.7 120 Td (Hq Miller jy) Tj T* (Agy) Tj ET");
        let plain = file(&content, "", "", "a letter");
        let document = pdf_syntax::Document::open_with_limits(plain, pdf_syntax::Limits::DEFAULT)
            .expect("it opens");
        let page = pdf_model::Pages::new(&document).get(0).expect("a page");
        let shown = pdf_model::interpret(&document, &page);
        let at = shown.text.find("Miller").expect("the word");
        let mut edges = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for placed in &shown.text_layer {
            if (at..at.saturating_add(6)).contains(&placed.span.start) {
                for [x, y] in placed.quad.as_chunks::<2>().0 {
                    edges = [
                        edges[0].min(*x),
                        edges[1].min(*y),
                        edges[2].max(*x),
                        edges[3].max(*y),
                    ];
                }
            }
        }
        let [left, bottom, right, top] = edges;
        let marked = file(
            &content,
            "",
            &format!("<< /Type /Annot /Subtype /Redact /Rect [{left} {bottom} {right} {top}] >>"),
            "a letter",
        );
        let (_, mut outputs) = blacked_out(marked);
        let (_, out) = outputs.pop().expect("a file");
        assert!(!holds(&out, "Miller"), "{size}");
    }
}

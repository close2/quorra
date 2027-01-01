//! A PDF 2.0 annotation's `/BM` goes into its appearance at part 2 (ADR 11613).
//!
//! ISO 32000-2 §12.5.5 composites an appearance's group over the page with the blend mode of Table 166's
//! `/BM`, and ISO 32000-1 section 12.5.5 composites it in `Normal`, knowing no such key. The output states none,
//! so its pages drawn by this reader are what a PDF 1.7 reader draws, and each is compared with the
//! source drawn as PDF 2.0 says.

use super::the_picture_is_always_had::drawn_at;
use super::*;

const TARGET: Target = Target::Two(Level::B);

/// A page half covered by a yellow square under the annotation `annotation`, object 6, which names
/// the forms 7 and 8: two squares that overlap, the second of them stating `form` besides its box.
fn blended(annotation: &str, form: &str) -> Vec<u8> {
    let marks = b"0 1 1 rg 0 0 30 30 re f 1 0.5 0.5 rg 10 10 30 30 re f";
    Conforming {
        header: Some("%PDF-2.0"),
        page: "/Annots [6 0 R]".to_owned(),
        contents: Some((String::new(), b"1 1 0 rg 0 0 100 200 re f".to_vec())),
        objects: vec![annotation.to_owned()],
        binary_objects: vec![
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Resources << >>",
                marks,
            ),
            stream(
                &format!("/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Resources << >> {form}"),
                marks,
            ),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The pixels of page one.
fn pixels(bytes: &[u8]) -> Vec<u8> {
    drawn_at(bytes, 72.0).data
}

/// How many samples of two drawings differ, and by how much at most; `None` where none does.
fn furthest(left: &[u8], right: &[u8]) -> Option<(usize, u8)> {
    assert_eq!(left.len(), right.len());
    let apart = || {
        left.iter()
            .zip(right)
            .map(|(left, right)| left.abs_diff(*right))
            .filter(|apart| *apart > 0)
    };
    apart().max().map(|most| (apart().count(), most))
}

#[test]
fn an_annotation_s_blend_mode_is_drawn_by_a_reader_that_knows_none_on_an_annotation() {
    const STAMP: &str = "<< /Type /Annot /Subtype /Stamp /Rect [60 60 140 120] /F 4 /BM /Multiply";
    for (name, annotation, form) in [
        ("no-group", format!("{STAMP} /AP << /N 7 0 R >> >>"), ""),
        (
            "a-knockout-group",
            format!("{STAMP} /AP << /N 8 0 R >> >>"),
            "/Group << /S /Transparency /K true /I true >>",
        ),
        (
            "turned",
            format!("{STAMP} /AP << /N 8 0 R >> >>"),
            "/Matrix [0 1 -1 0 7 3]",
        ),
        (
            "states",
            "<< /Type /Annot /Subtype /Stamp /Rect [60 60 140 120] /F 4 /BM /Difference \
             /AS /On /AP << /N << /On 7 0 R /Off 8 0 R >> >> >>"
                .to_owned(),
            "",
        ),
        (
            "constructed",
            "<< /Type /Annot /Subtype /Square /Rect [60 60 140 120] /F 4 /BM /Multiply \
             /C [1 0 1] /IC [0 1 1] /BS << /W 6 >> >>"
                .to_owned(),
            "",
        ),
    ] {
        let source = blended(&annotation, form);
        let (report, output) = convert(&source, TARGET, Authorisations::default());
        let text = conversion(&report).render();
        let output = written(&report, output);
        let held = holds(&output, TARGET);
        assert_eq!(
            held.verdict(),
            Verdict::Conforms,
            "{name}: {}",
            held.render()
        );
        assert!(output.starts_with(b"%PDF-1.7\n"), "{name}");
        assert!(
            conversion(&report)
                .past_iso_32000_1
                .iter()
                .any(|line| line.contains("written into the annotation's appearance")),
            "{name}: {text}"
        );
        let document = Document::open(&output[..]).expect("it opens");
        let page = pdf_model::Pages::new(&document).get(0).expect("a page");
        let annotations = pdf_model::page_annots(&document, &page.dict);
        for annotation in annotations.as_array().expect("one annotation") {
            let annotation = document.resolve(annotation);
            let stated = annotation.as_dict().expect("a dictionary");
            assert!(stated.get("BM").is_none(), "{name}: {stated:?}");
        }
        let before = pixels(&source);
        // §11.4.8 takes the backdrop out of a group's result, which this reader does in 8 bits: one
        // group more is one rounding more.
        let apart = furthest(&pixels(&output), &before);
        assert!(
            apart.is_none_or(|(_, most)| most <= 1),
            "{name}: the source's drawing, sample by sample: {apart:?}"
        );
        let plain = blended(
            &annotation
                .replace("/BM /Multiply", "")
                .replace("/BM /Difference", ""),
            form,
        );
        assert!(
            furthest(&pixels(&plain), &before).is_some_and(|(_, most)| most > 50),
            "{name}: the mode shows"
        );
        for_verapdf(&format!("annotation-blend-{name}.pdf"), &output);
    }
}

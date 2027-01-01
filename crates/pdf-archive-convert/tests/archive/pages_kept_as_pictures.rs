//! What the report says of the pages a conversion keeps as pictures: the layers a picture fixed, the
//! rows a picture did not answer and why, and the rows nobody weighed (ADRs 9870, 9871, 9923).

use super::annotation_flags::shipped;
use super::*;

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];
const TRANSFER: &str = "graphics/no-transfer-function-in-a-graphics-state";

/// A document of `pages` pages that each draw through the one transfer function, which inverts every
/// colour (ISO 32000-2 §10.5), the first holding a Sound of the layer object 9 whose appearance
/// holds an operator no standard defines where `sound`.
fn inverted(target: Target, pages: usize, sound: bool) -> Vec<u8> {
    inverted_beside(target, (pages, sound), "", b"")
}

/// [`inverted`], the first page stating the entries `beside` too and every page painting `then`.
fn inverted_beside(
    target: Target,
    (pages, sound): (usize, bool),
    beside: &str,
    then: &[u8],
) -> Vec<u8> {
    let resources = "/ColorSpace << /Cal [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >> \
                     /ExtGState << /G1 7 0 R >>";
    let first_page = 10_usize;
    let appearance = first_page.saturating_add(pages).saturating_sub(1);
    Conforming {
        target,
        catalog: "/OCProperties << /OCGs [9 0 R] /D << /Name (All) /Order [9 0 R] >> >>".to_owned(),
        page: format!("{} {beside}", if sound { "/Annots [6 0 R]" } else { "" }),
        resources: resources.to_owned(),
        more_pages: (first_page..appearance).collect(),
        objects: [
            "<< /Type /Annot /Subtype /Sound /Rect [120 30 160 70] /F 4 /OC 9 0 R \
             /AP << /N 11 0 R >> >>"
                .replace("11 0 R", &format!("{appearance} 0 R")),
            "<< /Type /ExtGState /TR 8 0 R >>".to_owned(),
            "<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned(),
            "<< /Type /OCG /Name (Spoken notes) >>".to_owned(),
        ]
        .into_iter()
        .chain((1..pages).map(|_| {
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
                 /Resources << {resources} >> >>"
            )
        }))
        .collect(),
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
            b"1 0 0 rg 0 0 40 40 re f 1 2 zz",
        )],
        contents: Some((
            String::new(),
            [
                b"/G1 gs /Cal cs 0 0 1 sc 10 10 50 50 re f ".as_slice(),
                then,
            ]
            .concat(),
        )),
        ..match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        }
    }
    .build()
}

/// §8.11.3.3 puts an annotation in a layer by its own `/OC`, so a picture its marks are drawn into
/// fixes that layer, and the page is reported with it.
#[test]
fn a_layer_an_annotation_drawn_into_the_picture_stands_in_is_named() {
    for target in TARGETS {
        let source = inverted(target, 1, true);
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let text = conversion(&report).render();
        assert!(output.is_some(), "{text}");
        let [page] = conversion(&report).photographed.as_slice() else {
            panic!("one page is a picture: {text}");
        };
        let layers = page
            .optional_content
            .as_ref()
            .expect("the document has layers");
        assert_eq!(
            layers
                .groups
                .iter()
                .map(|group| group.name.as_str())
                .collect::<Vec<_>>(),
            ["Spoken notes"],
            "{text}"
        );
        assert_eq!(layers.groups[0].drawn, Some(true));
    }
}

/// Where a picture that lacks a part is not accepted, a page holding an image nobody decodes is
/// refused;
/// the marks a picture was tried for change nothing of what the report says of that row: which step
/// failed and why, and never that its page was kept as a picture.
#[test]
fn a_row_no_picture_answered_says_why_and_not_that_its_page_is_one() {
    for target in TARGETS {
        let image = b"q 9 0 0 9 0 0 cm BI /W 2 /H 2 /CS /G /BPC 8 /F /Frobnicate ID abcd EI Q";
        let source = inverted_beside(target, (1, true), "", image);
        let mut plan = shipped("at-least-a-scan", target);
        plan.authorised.picture_incomplete = false;
        let (report, output) = convert_with_plan(&source, &plan);
        let text = conversion(&report).render();
        assert!(output.is_none(), "{text}");
        assert!(conversion(&report).photographed.is_empty(), "{text}");
        let said: Vec<_> = conversion(&report)
            .tried
            .iter()
            .filter(|tried| tried.site == TRANSFER)
            .collect();
        assert!(said.iter().all(|tried| tried.step.is_some()), "{text}");
        assert!(
            said.iter().any(|tried| tried.step == Some("picture:page")
                && tried
                    .because
                    .contains("unless picture-incomplete is authorised")),
            "{text}"
        );
    }
}

/// The marks of a Sound are drawn into the picture of its page, which answers the row they held, while
/// a space of more inks than the part admits in the page's own dictionary stays: the picture was taken and did
/// not answer that row, and the report says so of it.
#[test]
fn a_row_the_picture_of_the_marks_leaves_is_given_the_reason() {
    const COLOURANTS: &str = "implementation-limits/devicen-colourants";
    let target = Target::Two(Level::B);
    let inks: String = (0..33)
        .map(|at| format!("/Ink{at}"))
        .collect::<Vec<_>>()
        .join(" ");
    let private = format!(
        "/Private [/DeviceN [{inks}] /DeviceGray << /FunctionType 4 /Domain [0 1] /Range [0 1] /Length 0 >>]"
    );
    let source = inverted_beside(target, (1, true), &private, b"");
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
    let text = conversion(&report).render();
    // The picture of the marks does not answer the row, and the document as pictures does.
    assert!(output.is_some(), "{text}");
    let note = conversion(&report)
        .document_as_pictures
        .as_ref()
        .expect("the document as pictures");
    assert!(note.because.contains(COLOURANTS), "{text}");
    // Without that last step the row is refused, with the steps it was tried by.
    let mut plan = shipped("at-least-a-scan", target);
    plan.authorised.document_as_images = false;
    let (report, output) = convert_with_plan(&source, &plan);
    let text = conversion(&report).render();
    assert!(output.is_none(), "{text}");
    let said: Vec<_> = conversion(&report)
        .tried
        .iter()
        .filter(|tried| tried.site == COLOURANTS)
        .collect();
    assert!(!said.is_empty(), "{text}");
    assert!(said.iter().all(|tried| tried.step.is_some()), "{text}");
}

/// An object two pages use costs both their text under `at-least-a-scan`, as its file says.
#[test]
fn a_fault_in_an_object_two_pages_use_makes_both_of_them_pictures() {
    for target in TARGETS {
        let source = inverted(target, 2, false);
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        assert!(output.is_some(), "{}", conversion(&report).render());
        let pages: Vec<usize> = conversion(&report)
            .photographed
            .iter()
            .map(|page| page.page)
            .collect();
        assert_eq!(pages, [1, 2]);
    }
}

/// Each row a picture answers is asked whether the others' pictures answer it too, at one more
/// decision each. Past the bound the pictures stand, the file is written, and the rows nobody asked
/// are named.
#[test]
fn the_rows_not_weighed_past_the_bound_on_decisions_are_named() {
    let target = Target::Two(Level::B);
    let resources = "/ExtGState << /G1 8 0 R >> /Properties << /P1 9 0 R >> \
                     /ColorSpace << /CS1 10 0 R /Cal [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >>";
    let contents = format!(
        "{}/G1 gs /Note /P1 BDC EMC /CS1 cs /Cal cs 0 0 1 sc 10 10 50 50 re f 1 2 zz 99999999999 J {}",
        "q ".repeat(40),
        "Q ".repeat(40)
    );
    let source = Conforming {
        resources: resources.to_owned(),
        more_pages: vec![6],
        objects: vec![
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
                 /Resources << {resources} >> >>"
            ),
            "<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned(),
            "<< /Type /ExtGState /TR 7 0 R >>".to_owned(),
            format!(
                "<< /A 99999999999 /B 1{}.0 /C ({}) /D /{} >>",
                "0".repeat(45),
                "s".repeat(40_000),
                "N".repeat(200)
            ),
            format!(
                "[/DeviceN [{}] /DeviceGray 7 0 R]",
                (0..40)
                    .map(|ink| format!("/Ink{ink}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        ],
        contents: Some((String::new(), contents.into_bytes())),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
    let text = conversion(&report).render();
    assert!(output.is_some(), "{text}");
    assert_eq!(conversion(&report).photographed.len(), 2, "{text}");
    let unweighed = &conversion(&report).pictures_not_weighed;
    assert!(!unweighed.is_empty(), "{text}");
    for row in unweighed {
        assert!(
            conversion(&report)
                .photographed
                .iter()
                .any(|page| page.requirements.iter().any(|held| held == row)),
            "{row}: {text}"
        );
        assert!(text.contains(row));
    }
}

//! An object the base standard does not admit takes the pages that draw with it, and no other (ADR
//! 11609).
//!
//! ISO 19005-2 and ISO 19005-4 section 5.1 hold a file to the base standard, which gives a stream whose
//! filter cannot decode its data no meaning. This reader draws the page without what it could not
//! read, so a picture of that page is what the window showed. A page that reaches no such object
//! through its contents and its resources (ISO 32000-2 §7.8.3) shows nothing of it and has nothing to
//! be pictured for.

use super::annotation_flags::shipped;
use super::*;

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];
const BASE_STANDARD: &str = "conformance/adheres-to-the-base-standard";
const TEXT: &[u8] = b"0 0 1 rg 20 20 60 60 re f";

/// zlib framing over a block of a type RFC 1951 does not define, so that nothing decodes.
const NO_BLOCK: [u8; 8] = [120, 156, 255, 255, 255, 255, 255, 255];

/// Three pages of one blue square, the middle one of which draws `drawn` through `resources` too;
/// objects 10 and up are `objects` and object 9 is the stream nobody decodes, stated with `broken`. The
/// first page states the first of `first` in its resources and draws the second, and the middle one
/// states `page` beside its own.
fn three_pages(
    target: Target,
    (broken, resources, drawn): (&str, &str, &str),
    objects: &[&str],
    (first, page): ((&str, &str), &str),
) -> Vec<u8> {
    Conforming {
        resources: first.0.to_owned(),
        contents: Some((String::new(), [TEXT, first.1.as_bytes()].concat())),
        more_pages: vec![6, 7],
        objects: vec![
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 8 0 R \
                 /Resources << {resources} >> {page} >>"
            ),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents {} 0 R \
                 /Resources << >> >>",
                objects.len().saturating_add(10)
            ),
        ],
        binary_objects: [
            stream("", &[TEXT, b" ", drawn.as_bytes()].concat()),
            stream(&format!("{broken} /Filter /FlateDecode"), &NO_BLOCK),
        ]
        .into_iter()
        .chain(objects.iter().map(|object| object.as_bytes().to_vec()))
        .chain([stream("", TEXT)])
        .collect(),
        ..match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        }
    }
    .build()
}

/// The pages a conversion kept as pictures, counting from one.
fn pictured(report: &Converted) -> Vec<usize> {
    conversion(report)
        .photographed
        .iter()
        .map(|page| page.page)
        .collect()
}

/// The content of page `index`, counting from nought, of `bytes`.
fn content_of(bytes: &[u8], index: usize) -> String {
    let document = Document::open(bytes).expect("it opens");
    let page = pdf_model::Pages::new(&document)
        .get(index)
        .expect("the page");
    let (content, _) = page.content_with_report(&document);
    String::from_utf8_lossy(&content).trim_end().to_owned()
}

/// Every kind of object a page draws with, each the stream nobody decodes or drawn through it.
const KINDS: [(&str, &str, &str, &str, &[&str]); 6] = [
    (
        "a function under a shading",
        "/FunctionType 0 /Domain [0 1] /Range [0 1 0 1 0 1] /Size [2] /BitsPerSample 8",
        "/Shading << /S 10 0 R >>",
        "/S sh",
        &["<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 200 0] /Function 9 0 R >>"],
    ),
    (
        "a function under a shading pattern",
        "/FunctionType 0 /Domain [0 1] /Range [0 1 0 1 0 1] /Size [2] /BitsPerSample 8",
        "/Pattern << /P 10 0 R >>",
        "/Pattern cs /P scn 100 100 50 50 re f",
        &[
            "<< /Type /Pattern /PatternType 2 /Shading 11 0 R >>",
            "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 200 0] /Function 9 0 R >>",
        ],
    ),
    (
        "a tiling pattern",
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 9 9] /XStep 9 \
         /YStep 9 /Resources << >>",
        "/Pattern << /P 9 0 R >>",
        "/Pattern cs /P scn 100 100 50 50 re f",
        &[],
    ),
    (
        "a form",
        "/Type /XObject /Subtype /Form /BBox [0 0 50 50] /Resources << >>",
        "/XObject << /X 9 0 R >>",
        "/X Do",
        &[],
    ),
    (
        "an image",
        "/Type /XObject /Subtype /Image /Width 9 /Height 9 /ColorSpace /DeviceRGB \
         /BitsPerComponent 8",
        "/XObject << /X 9 0 R >>",
        "q 50 0 0 50 100 100 cm /X Do Q",
        &[],
    ),
    (
        "a mesh inside a form",
        "/ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 8 /BitsPerComponent 8 \
         /BitsPerFlag 8 /Decode [0 200 0 200 0 1 0 1 0 1]",
        "/XObject << /X 10 0 R >>",
        "/X Do",
        &[
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Length 5 \
             /Resources << /Shading << /S 9 0 R >> >> >>\nstream\n/S sh\nendstream",
        ],
    ),
];

#[test]
fn a_page_drawing_with_an_undecodable_object_is_a_picture_and_its_neighbours_are_not() {
    for target in TARGETS {
        for (kind, broken, resources, drawn, objects) in KINDS {
            let source = three_pages(target, (broken, resources, drawn), objects, (("", ""), ""));
            let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
            let output = written(&report, output);
            let text = conversion(&report).render();
            assert!(
                conversion(&report).document_as_pictures.is_none(),
                "{kind}: {text}"
            );
            assert_eq!(pictured(&report), [2], "{kind}: {text}");
            let held = holds(&output, target);
            assert_eq!(
                held.verdict(),
                Verdict::Conforms,
                "{kind}: {}",
                held.render()
            );
            for index in [0, 2] {
                assert_eq!(
                    content_of(&output, index).as_bytes(),
                    TEXT,
                    "{kind}: page {index} keeps its content"
                );
            }
            for_verapdf(
                &format!("only-the-page-{}-{target}.pdf", kind.replace(' ', "-")).replace('/', "-"),
                &output,
            );
        }
    }
}

/// A resource dictionary may name what no operator of the page draws (§7.8.3): such a page shows
/// nothing of the object, so it keeps its content and its text and loses the name alone.
#[test]
fn a_page_that_only_names_the_object_keeps_its_content_and_loses_the_name() {
    for target in TARGETS {
        let (_, broken, resources, drawn, objects) = KINDS[0];
        let source = three_pages(
            target,
            (broken, resources, drawn),
            objects,
            (("/Shading << /S 10 0 R >>", ""), ""),
        );
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        let text = conversion(&report).render();
        assert_eq!(pictured(&report), [2], "{text}");
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{text}"
        );
        assert_eq!(content_of(&output, 0).as_bytes(), TEXT);
        let document = Document::open(&output[..]).expect("it opens");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let shadings = document.get_key(&page.resources, "Shading");
        assert!(
            shadings
                .as_dict()
                .is_none_or(|names| names.get("S").is_none()),
            "{shadings:?}"
        );
    }
}

/// Two pages that both draw with the object are both pictures: what each shows of it is the nothing
/// the window showed, and no shared object is written for one of them.
#[test]
fn every_page_that_draws_with_a_shared_object_is_a_picture() {
    for target in TARGETS {
        let (_, broken, resources, _, _) = KINDS[4];
        let source = three_pages(
            target,
            (broken, resources, "q 50 0 0 50 100 100 cm /X Do Q"),
            &[],
            ((resources, " q 50 0 0 50 0 0 cm /X Do Q"), ""),
        );
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        assert_eq!(pictured(&report), [1, 2]);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(content_of(&output, 2).as_bytes(), TEXT);
    }
}

/// An annotation that stays on its page keeps its appearance, so one whose appearance nobody decodes
/// is not answered by the content of the page alone.
#[test]
fn an_undecodable_appearance_is_answered_on_its_own_page() {
    for target in TARGETS {
        let source = three_pages(
            target,
            (
                "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Resources << >>",
                "",
                "",
            ),
            &["<< /Type /Annot /Subtype /Stamp /Rect [100 100 140 140] /F 4 /AP << /N 9 0 R >> >>"],
            (("", ""), "/Annots [10 0 R]"),
        );
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        let text = conversion(&report).render();
        assert!(conversion(&report).document_as_pictures.is_none(), "{text}");
        assert!(pictured(&report).iter().all(|page| *page == 2), "{text}");
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{text}"
        );
        assert_eq!(content_of(&output, 0).as_bytes(), TEXT);
    }
}

/// An undecodable stream no page draws with, and no name reaches, is no reason for a picture.
#[test]
fn an_undecodable_object_nothing_draws_leaves_every_page_as_it_is() {
    for target in TARGETS {
        let (_, broken, resources, _, objects) = KINDS[0];
        let source = three_pages(target, (broken, resources, ""), objects, (("", ""), ""));
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = written(&report, output);
        let text = conversion(&report).render();
        assert_eq!(pictured(&report), [0_usize; 0], "{text}");
        assert!(
            !matches!(decision(&report, BASE_STANDARD), Decision::Refused(_)),
            "{text}"
        );
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{text}"
        );
    }
}

/// A form whose data stands outside the file is refused by another row than an undecodable one is, and
/// the answer is the same: the page that draws it is a picture, and a page that only names it loses the
/// name, a picture of it holding nothing that its content does not.
#[test]
fn a_form_kept_outside_the_file_that_a_page_only_names_makes_no_picture() {
    let outside = "<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
                   /F (elsewhere.bin) /Resources << >> /Length 0 >>\nstream\n\nendstream";
    let resources = "/XObject << /X1 10 0 R >>";
    for target in TARGETS {
        for (drawn, pages) in [("", vec![]), ("/X1 Do", vec![2_usize])] {
            let unbroken = ("", resources, drawn);
            let source = three_pages(target, unbroken, &[outside], ((resources, ""), ""));
            let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
            let output = written(&report, output);
            let text = conversion(&report).render();
            assert_eq!(pictured(&report), pages, "{text}");
            assert!(conversion(&report).document_as_pictures.is_none(), "{text}");
            assert_eq!(content_of(&output, 0).as_bytes(), TEXT, "{text}");
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{text}"
            );
        }
    }
}

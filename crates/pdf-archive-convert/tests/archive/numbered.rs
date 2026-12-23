//! What a repair edits converts the same whether the source wrote it as an object of its own or
//! inside its parent (ISO 32000-2 §7.3.10, ADR 9853).

use pdf_archive::{Flavour, Level, Target, Verdict};
use pdf_archive_convert::{Authorisations, Converted};
use pdf_syntax::object::Object;
use pdf_syntax::{Document, Limits};

use super::shared::Conforming;
use super::{conversion, convert, holds, stream};

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// How a page holds its one annotation.
#[derive(Clone, Copy, Debug)]
enum Written {
    /// As object 6, which `/Annots` names.
    Numbered,
    /// Directly in the page's `/Annots` array.
    InThePage,
    /// Directly in an array that is itself object 6.
    InAnArrayObject,
}

/// A page with the annotation `body`, object 7 an appearance stream it may name.
fn annotated(target: Target, body: &str, written: Written) -> Vec<u8> {
    let (page, held) = match written {
        Written::Numbered => ("/Annots [6 0 R]".to_owned(), body.to_owned()),
        Written::InThePage => (format!("/Annots [{body}]"), "<< >>".to_owned()),
        Written::InAnArrayObject => ("/Annots 6 0 R".to_owned(), format!("[{body}]")),
    };
    Conforming {
        target,
        page,
        objects: vec![held],
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
            b"0 0 1 rg 0 0 40 40 re f",
        )],
        ..match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        }
    }
    .build()
}

/// Each requirement's decision, by name.
fn decided(report: &Converted) -> Vec<(&'static str, String)> {
    conversion(report)
        .decided
        .iter()
        .map(|decided| (decided.requirement, format!("{:?}", decided.decision)))
        .collect()
}

/// Converts `body` written each way, holds each output to its target, and holds the two direct
/// ways to the numbered one's decisions.
fn converts_alike(body: &str, authorised: Authorisations) -> Vec<Vec<u8>> {
    let mut outputs = Vec::new();
    for target in TARGETS {
        let (numbered, output) = convert(
            &annotated(target, body, Written::Numbered),
            target,
            authorised,
        );
        outputs.push(output.unwrap_or_else(|| panic!("{}", conversion(&numbered).render())));
        for written in [Written::InThePage, Written::InAnArrayObject] {
            let (report, output) = convert(&annotated(target, body, written), target, authorised);
            let output =
                output.unwrap_or_else(|| panic!("{written:?}: {}", conversion(&report).render()));
            let held = holds(&output, target);
            assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
            assert_eq!(decided(&report), decided(&numbered), "{target} {written:?}");
            assert_eq!(
                conversion(&report).removed_annotations.len(),
                conversion(&numbered).removed_annotations.len()
            );
            assert_eq!(
                conversion(&report).appearances.len(),
                conversion(&numbered).appearances.len()
            );
            outputs.push(output);
        }
    }
    outputs
}

/// ISO 19005-2 section 6.3.1 and ISO 19005-4 section 6.3.1 admit no `Movie` annotation, and the
/// loss of one is authorised.
#[test]
fn an_annotation_no_part_admits_leaves_its_page_wherever_it_is_written() {
    converts_alike(
        "<< /Type /Annot /Subtype /Movie /Rect [10 10 50 50] /F 4 /AP << /N 7 0 R >> >>",
        Authorisations {
            forbidden_annotation: true,
            ..Authorisations::default()
        },
    );
}

/// Section 6.3.3 asks an appearance of the annotation, which the converter constructs from the
/// annotation's own entries.
#[test]
fn an_annotation_with_no_appearance_is_given_one_wherever_it_is_written() {
    let square = "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] /F 4 /C [1 0 0] >>";
    for output in converts_alike(square, Authorisations::default()) {
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("the output");
        let page = pdf_model::Pages::new(&document)
            .get(0)
            .expect("a page")
            .dict;
        let annotations = document.get_key(&page, "Annots");
        let annotation = document.resolve(&annotations.as_array().expect("the array")[0]);
        assert!(
            annotation
                .as_dict()
                .is_some_and(|dict| matches!(dict.get("AP"), Some(Object::Dictionary(_)))),
            "{annotation:?}"
        );
    }
}

/// An action chained from one the part admits, written inside it inside an annotation inside the
/// page: every link of the way down is given a number, and the forbidden one goes.
#[test]
fn a_forbidden_action_chained_inside_a_direct_annotation_is_removed() {
    converts_alike(
        "<< /Type /Annot /Subtype /Link /Rect [10 10 50 50] /F 4 /A << /S /URI /URI (a) \
         /Next << /S /Launch /F (b) >> >> >>",
        Authorisations {
            interactive_behaviour: true,
            ..Authorisations::default()
        },
    );
}

/// A page whose resources are `resources`, with each `@` a dictionary of `bodies` in turn: as an
/// object the entry names, or written directly in the entry.
fn resourced(
    target: Target,
    (resources, content): (&str, &str),
    bodies: &[&str],
    inside: bool,
) -> Vec<u8> {
    // The later bodies are what the earlier ones hold, so the innermost is placed first.
    let mut held: Vec<String> = Vec::new();
    for (at, body) in bodies.iter().enumerate().rev() {
        let body = held
            .pop()
            .map_or_else(|| (*body).to_owned(), |inner| body.replace('@', &inner));
        if inside {
            held.push(body);
        } else {
            held.push(format!("{} 0 R", at.saturating_add(6)));
        }
    }
    let objects = if inside {
        Vec::new()
    } else {
        bodies
            .iter()
            .enumerate()
            .map(|(at, body)| body.replace('@', &format!("{} 0 R", at.saturating_add(7))))
            .collect()
    };
    let outermost = held.pop().expect("one body at least");
    Conforming {
        resources: resources.replace('@', &outermost),
        contents: Some((String::new(), content.as_bytes().to_vec())),
        objects,
        ..match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        }
    }
    .build()
}

/// A graphics state, its halftone, a component of that halftone and a font are repaired where they
/// are written: §7.3.10 makes the object and the direct dictionary one value.
#[test]
fn a_resource_no_part_admits_is_repaired_wherever_it_is_written() {
    const STATE: (&str, &str) = ("/ExtGState << /G1 @ >>", "/G1 gs 0 0 10 10 re f");
    const NAMED_SCREEN: &str = "<< /Type /Halftone /HalftoneType 1 /Frequency 60 /Angle 45 \
         /SpotFunction /Round /HalftoneName (screen) >>";
    let shapes: [(&str, (&str, &str), &[&str]); 7] = [
        ("transfer", STATE, &["<< /Type /ExtGState /TR /Identity >>"]),
        ("second", STATE, &["<< /Type /ExtGState /TR2 /Identity >>"]),
        ("blend", STATE, &["<< /Type /ExtGState /BM [/Sepia] >>"]),
        ("intent", STATE, &["<< /Type /ExtGState /RI /Vivid >>"]),
        (
            "halftone",
            STATE,
            &["<< /Type /ExtGState /HT @ >>", NAMED_SCREEN],
        ),
        (
            "component",
            STATE,
            &[
                "<< /Type /ExtGState /HT @ >>",
                "<< /Type /Halftone /HalftoneType 5 /Default @ >>",
                NAMED_SCREEN,
            ],
        ),
        (
            "font",
            ("/Font << /F1 @ >>", "BT /F1 12 Tf 10 100 Td (Hello) Tj ET"),
            &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"],
        ),
    ];
    for target in TARGETS {
        let text = pdf_archive_convert::profiles::named("at-least-a-scan")
            .expect("a shipped profile")
            .text;
        let authorised = pdf_archive_convert::Configuration::read(text, target)
            .expect("it reads")
            .authorisations(target);
        for (name, page, bodies) in shapes {
            let of = |inside| {
                let source = resourced(target, page, bodies, inside);
                assert_ne!(
                    holds(&source, target).verdict(),
                    Verdict::Conforms,
                    "{target} {name}"
                );
                let (report, output) = convert(&source, target, authorised);
                let output = output
                    .unwrap_or_else(|| panic!("{name} {inside}: {}", conversion(&report).render()));
                assert_eq!(
                    holds(&output, target).verdict(),
                    Verdict::Conforms,
                    "{target} {name}"
                );
                decided(&report)
            };
            assert_eq!(of(true), of(false), "{target} {name}");
        }
    }
}

/// A form named by the resources a page inherits is the page's form (§7.7.3.4), so what it paints in
/// a device colour is given the default its own resource dictionary has to state, as where the page
/// states that dictionary itself, and by the same one conversion.
#[test]
fn a_form_named_by_inherited_resources_is_given_its_default_colour_space() {
    const NAMES: &str = "<< /XObject << /Fm0 5 0 R >> >>";
    let target = Target::Two(Level::B);
    for (node, page, own) in [
        ("", format!("/Resources {NAMES}"), "null"),
        ("/Resources 6 0 R", String::new(), NAMES),
        (&*format!("/Resources {NAMES}"), String::new(), "null"),
    ] {
        let content = "0 0 0 1 k 0 0 5 5 re f 1 0 0 rg 5 5 2 2 re f";
        let source = format!(
            "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] {node} >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 4 0 R {page} >>\n\
             endobj\n4 0 obj\n<< /Length 7 >>\nstream\n/Fm0 Do\nendstream\nendobj\n\
             5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Resources << >> \
             /Length {} >>\nstream\n{content}\nendstream\nendobj\n6 0 obj\n{own}\nendobj\n\
             trailer\n<< /Root 1 0 R >>\n",
            content.len()
        );
        let (report, output) = convert(source.as_bytes(), target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{node:?}: {}", conversion(&report).render()));
        assert_eq!(conversion(&report).settled, [] as [&str; 0], "{node:?}");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    }
}

/// The way a source is held does not decide whether what is inside its parent is reached: encrypted
/// with an empty user password, and with its cross-reference table lost, the same annotation leaves
/// the same page, and what the source failed besides is still what the conversion answers.
#[test]
fn an_annotation_in_an_encrypted_or_a_rebuilt_source_leaves_its_page_too() {
    let target = Target::Four(Flavour::Plain);
    let body = "<< /Type /Annot /Subtype /Movie /Rect [10 10 50 50] /F 4 /AP << /N 7 0 R >> >>";
    let authorised = Authorisations {
        forbidden_annotation: true,
        encryption: true,
        ..Authorisations::default()
    };
    let encrypted = |written| super::recovered::encrypted(&annotated(target, body, written));
    let rebuilt = |written| {
        let mut bytes = annotated(target, body, written);
        let at = bytes
            .windows(9)
            .rposition(|window| window == b"startxref")
            .expect("the file ends in one");
        bytes.truncate(at);
        bytes.extend_from_slice(b"startxref\n999999\n%%EOF\n");
        bytes
    };
    let sources: [&dyn Fn(Written) -> Vec<u8>; 2] = [&encrypted, &rebuilt];
    for source in sources {
        let (numbered, output) = convert(&source(Written::Numbered), target, authorised);
        assert!(output.is_some(), "{}", conversion(&numbered).render());
        let (report, output) = convert(&source(Written::InThePage), target, authorised);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert_eq!(decided(&report), decided(&numbered));
        assert_eq!(conversion(&report).removed_annotations.len(), 1);
        assert_eq!(
            conversion(&report).protection.is_some(),
            conversion(&numbered).protection.is_some(),
            "the encryption the file lost is named either way"
        );
    }
}

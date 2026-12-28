//! What a repair edits converts the same whether the source wrote it as an object of its own or
//! inside its parent (ISO 32000-2 §7.3.10, ADR 9853).

use pdf_archive::{Flavour, Level, Target, Verdict};
use pdf_archive_convert::{Authorisations, Converted, Decision, Rewrite};
use pdf_syntax::object::{Object, ObjectId};
use pdf_syntax::{Document, Limits};
use pdf_transform::{Budget, MemorySinks, Policy, Source};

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

/// What a source is given to fail one more requirement.
type Fault = dyn Fn(Vec<u8>) -> Vec<u8>;

/// What is written inside its parent is reached whatever else the source fails, an update that gives
/// it a number included that writes a file identifier where the trailer states none (ISO 32000-2
/// §14.4) or ends a file that states more after its last `%%EOF`: those findings are decided as they
/// are where the annotation has a number.
#[test]
fn a_finding_the_numbering_itself_would_answer_is_no_reason_to_leave_it() {
    let body = "<< /Type /Annot /Subtype /Movie /Rect [10 10 50 50] /F 4 /AP << /N 7 0 R >> >>";
    let without_an_identifier = |mut bytes: Vec<u8>| {
        // One key misspelt in its own length, so every offset of the table stands.
        let at = bytes
            .windows(5)
            .rposition(|window| window == b"/ID [")
            .expect("the trailer states one");
        bytes[at..at + 3].copy_from_slice(b"/IX");
        bytes
    };
    let with_more_after_it = |mut bytes: Vec<u8>| {
        bytes.extend_from_slice(b"\n\nmore\n");
        bytes
    };
    let faults: [(&str, &Fault); 2] = [
        ("file-structure/file-identifier", &without_an_identifier),
        (
            "file-structure/nothing-after-the-last-end-of-file-marker",
            &with_more_after_it,
        ),
    ];
    let authorised = Authorisations {
        forbidden_annotation: true,
        ..Authorisations::default()
    };
    for target in TARGETS {
        for (row, fault) in faults {
            // ISO 19005-4 section 6.1.3 alone forbids data after the last marker.
            if target == TARGETS[0] && row.ends_with("end-of-file-marker") {
                continue;
            }
            let (numbered, output) = convert(
                &fault(annotated(target, body, Written::Numbered)),
                target,
                authorised,
            );
            assert!(output.is_some(), "{}", conversion(&numbered).render());
            assert!(
                conversion(&numbered)
                    .decided
                    .iter()
                    .any(|decided| decided.requirement == row),
                "the source fails {row}"
            );
            for written in [Written::InThePage, Written::InAnArrayObject] {
                let source = fault(annotated(target, body, written));
                let (report, output) = convert(&source, target, authorised);
                let output =
                    output.unwrap_or_else(|| panic!("{row}: {}", conversion(&report).render()));
                let held = holds(&output, target);
                assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
                assert_eq!(decided(&report), decided(&numbered), "{row}, {written:?}");
            }
        }
    }
}

/// Two pages that each write the same font in their own resources: §7.3.10 makes the dictionary one
/// value wherever it stands, so it becomes one object, repaired once, though the check found it on
/// each page.
#[test]
fn one_font_written_in_two_pages_becomes_one_object() {
    let font = "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
                /Encoding /WinAnsiEncoding >> >>";
    for target in TARGETS {
        let source = Conforming {
            target,
            resources: font.to_owned(),
            more_pages: vec![6],
            objects: vec![format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << {font} >> \
                 /Contents 4 0 R >>"
            )],
            contents: Some((String::new(), b"BT /F1 20 Tf 20 100 Td (Ab) Tj ET".to_vec())),
            ..match target {
                Target::Two(_) => Conforming::part_two(),
                Target::Four(_) => Conforming::default(),
            }
        }
        .build();
        let mut authorised = Authorisations::default();
        for loss in pdf_archive_convert::Loss::ALL {
            authorised.authorise(loss);
        }
        // The rewrite of the font alone is asked, not the outlines or the picture after it.
        authorised.program_redrawn = false;
        authorised.stand_in_outlines = false;
        let (report, output) = convert(&source, target, authorised);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let fonts = document
            .xref()
            .object_numbers()
            .filter(|number| {
                let object = document.get(document.defined_id(*number));
                object.as_dict().is_some_and(|dict| {
                    dict.get("Type")
                        .and_then(Object::as_name)
                        .is_some_and(|name| name.as_bytes() == b"Font")
                        && dict.get("BaseFont").is_some()
                })
            })
            .count();
        assert_eq!(fonts, 1, "one font for both pages");
        assert_eq!(pdf_model::Pages::new(&document).every().len(), 2);
    }
}

/// ISO 19005-2 section 6.9 asks each configuration's `/Order` to list every group. A `/Configs` array may be an object of its own (ISO 32000-2 §7.3.10), and a configuration written
/// directly in it is repaired as one written anywhere else.
#[test]
fn a_configuration_written_in_an_array_of_its_own_is_repaired() {
    let target = Target::Two(Level::B);
    for configs in ["[<< /Name (Second) /Order [] >>]", "7 0 R"] {
        let source = Conforming {
            catalog: format!(
                "/OCProperties << /OCGs [6 0 R] /D << /Name (First) /Order [6 0 R] >> /Configs \
                 {configs} >>"
            ),
            objects: vec![
                "<< /Type /OCG /Name (Layer) >>".to_owned(),
                "[<< /Name (Second) /Order [] >>]".to_owned(),
            ],
            ..Conforming::part_two()
        }
        .build();
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    }
}

/// `bytes` with a `startxref` that names no table, so that the reader finds the objects by scanning.
fn with_the_table_lost(mut bytes: Vec<u8>) -> Vec<u8> {
    let at = bytes
        .windows(9)
        .rposition(|window| window == b"startxref")
        .expect("the file ends in one");
    bytes.truncate(at);
    bytes.extend_from_slice(b"startxref\n999999\n%%EOF\n");
    bytes
}

/// What the first page of the file draws, decoded.
fn drawn(output: &[u8]) -> String {
    let document = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("a page")
        .dict;
    let contents = document.get_key(&page, "Contents");
    let contents = contents.as_stream().expect("one stream");
    let data = document.decoded_stream_data(contents).expect("it decodes");
    String::from_utf8_lossy(&data).trim().to_owned()
}

/// A source whose cross-reference table is rebuilt and that holds a link converts as it does without
/// one, however its values are spelled: ISO 32000-2 §7.3.3 lets the integer a writer states stand for
/// a real of whole value, §7.3.8.2 has a stream's `/Length` be a number wherever the file held it, and
/// §7.3.9 makes an entry whose value is null no entry.
#[test]
fn a_rebuilt_source_with_a_link_converts_however_its_values_are_spelled() {
    let target = Target::Two(Level::B);
    let form = "<< /Type /XObject /Subtype /Form /BBox [0 0 40 40] /Resources 6 0 R /Length 9 0 R \
                >>\nstream\n0 0 m\nendstream";
    for (page, resources, objects) in [
        (
            "/CropBox [0.0 0.0 200.0 200.0] /Rotate 6 0 R",
            "",
            vec!["7 0 R", "0"],
        ),
        ("/Rotate 6 0 R /Metadata null", "", vec!["7 0 R", "0"]),
        (
            "",
            "/XObject << /X0 8 0 R >>",
            vec!["7 0 R", "<< >>", form, "5"],
        ),
    ] {
        let source = with_the_table_lost(
            Conforming {
                page: page.to_owned(),
                resources: resources.to_owned(),
                objects: objects.into_iter().map(str::to_owned).collect(),
                ..Conforming::part_two()
            }
            .build(),
        );
        let output = convert(&source, target, Authorisations::default()).1;
        let output = output.unwrap_or_else(|| panic!("{page}{resources}: no file is written"));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    }
}

/// A one-page file whose catalog, page tree and page are in the object stream 6, `/N` of which is
/// `count`, and whose objects 10 to 12 are `rest`.
fn packed(count: &str, rest: [&str; 3]) -> Vec<u8> {
    use std::fmt::Write as _;

    let members = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents 4 0 R >>",
    ];
    let (mut header, mut bodies) = (String::new(), String::new());
    for (number, member) in (1..).zip(members) {
        let _ = write!(header, "{number} {} ", bodies.len());
        bodies.push_str(member);
        bodies.push(' ');
    }
    let mut out = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut entries = [[0_u8; 4]; 13];
    let mut object = |number: usize, body: &str| {
        let at = u16::try_from(out.len())
            .expect("a small file")
            .to_be_bytes();
        entries[number] = [1, at[0], at[1], 0];
        out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    };
    object(4, "<< /Length 15 >>\nstream\n0 0 m 5 5 l h n\nendstream");
    object(
        6,
        &format!(
            "<< /Type /ObjStm /N {count} /First {} /Length {} >>\nstream\n{header}{bodies}\nendstream",
            header.len(),
            header.len().saturating_add(bodies.len()),
        ),
    );
    for (number, body) in (10..).zip(rest) {
        object(number, body);
    }
    for (index, number) in (0_u8..).zip(1..=3_usize) {
        entries[number] = [2, 0, 6, index];
    }
    let at = out.len();
    entries[5] = [1, 0, 0, 0];
    entries[5][1..3].copy_from_slice(&u16::try_from(at).expect("a small file").to_be_bytes());
    out.extend_from_slice(
        format!(
            "5 0 obj\n<< /Type /XRef /Size 13 /W [1 2 1] /Root 1 0 R /ID [<00112233445566778899aabb\
             ccddeeff> <00112233445566778899aabbccddeeff>] /Length {} >>\nstream\n",
            entries.as_flattened().len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(entries.as_flattened());
    out.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n").as_bytes());
    out
}

/// An object stream is not written again, so the links an entry of it goes through stay links
/// (ISO 32000-2 §7.5.7, §7.3.10): with one of them null the stream would hold nothing, and the page
/// in it would be gone.
#[test]
fn a_page_in_an_object_stream_whose_count_is_named_through_links_is_kept() {
    let target = Target::Two(Level::B);
    let made = |count, rest| {
        let (report, output) = convert(&packed(count, rest), target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        (decided(&report), drawn(&output))
    };
    let direct = made("3", ["true", "true", "true"]);
    assert_eq!(direct.1, "0 0 m 5 5 l h n");
    assert_eq!(made("10 0 R", ["3", "true", "true"]), direct);
    assert_eq!(made("10 0 R", ["11 0 R", "12 0 R", "3"]), direct);
}

/// The encryption dictionary is read before any object and is not written again, so a link that names
/// the filter of its streams stays (ISO 32000-2 §7.6.2, Table 20): with it null every stream left as it
/// was would be read under `Identity`, as its own cipher text.
#[test]
fn a_page_whose_filter_is_named_through_links_is_decrypted() {
    let target = Target::Four(Flavour::Plain);
    let authorised = Authorisations {
        encryption: true,
        ..Authorisations::default()
    };
    let source = super::recovered::encrypted(
        &Conforming {
            contents: Some((String::new(), b"0 0 m 5 5 l h n".to_vec())),
            objects: vec!["7 0 R".to_owned(), "8 0 R".to_owned(), "/StdCF".to_owned()],
            ..Conforming::default()
        }
        .build(),
    );
    for named in ["6 0 R", "7 0 R", "8 0 R"] {
        let direct = b"/StmF /StdCF";
        let at = source
            .windows(direct.len())
            .position(|window| window == direct)
            .expect("the encryption dictionary names its filter");
        let mut source = source.clone();
        source[at..at + direct.len()].copy_from_slice(format!("/StmF {named} ").as_bytes());
        let (report, output) = convert(&source, target, authorised);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(drawn(&output), "0 0 m 5 5 l h n", "{named}");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    }
}

/// A chain longer than this reader follows is read as null, and the report says that a value was not
/// read; one that comes back to itself is null for every reader, and nothing was cut.
#[test]
fn a_chain_past_the_bound_is_said_and_a_ring_is_not() {
    let target = Target::Two(Level::B);
    let long: Vec<String> = (7..77)
        .map(|next| format!("{next} 0 R"))
        .chain(["[]".to_owned()])
        .collect();
    let ring = vec!["7 0 R".to_owned(), "6 0 R".to_owned()];
    for (objects, cuts) in [
        (long, vec!["syntax/reference-chain-depth"]),
        (ring, Vec::new()),
    ] {
        let source = Conforming {
            page: "/Annots 6 0 R".to_owned(),
            objects,
            metadata: super::shared::Packet::Unnamed,
            ..Conforming::part_two()
        }
        .build();
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let said: Vec<&str> = conversion(&report)
            .cuts
            .iter()
            .map(|cut| cut.bound.name)
            .collect();
        assert_eq!(said, cuts);
    }
}

/// A link to an object nothing defines is null, and one to an object of another generation than 0
/// leads to it (ISO 32000-2 §7.3.10).
#[test]
fn a_link_to_nothing_and_one_to_a_later_generation_are_followed() {
    let target = Target::Two(Level::B);
    let source = |page: &str, objects: Vec<String>| {
        Conforming {
            page: page.to_owned(),
            objects,
            metadata: super::shared::Packet::Unnamed,
            ..Conforming::part_two()
        }
        .build()
    };
    let nothing = source("/Annots 6 0 R", vec!["99 0 R".to_owned()]);
    let movie = "[<< /Type /Annot /Subtype /Movie /Rect [10 10 50 50] /F 4 >>]".to_owned();
    let mut later = source("/Annots 6 0 R", vec!["7 1 R".to_owned(), movie]);
    let header = b"\n7 0 obj";
    let at = later
        .windows(header.len())
        .position(|window| window == header)
        .expect("object 7")
        + 1;
    later[at + 2] = b'1';
    let entry = format!("{at:010} 00000 n");
    let found = later
        .windows(entry.len())
        .position(|window| window == entry.as_bytes())
        .expect("its entry");
    later[found + 15] = b'1';
    let authorised = Authorisations {
        forbidden_annotation: true,
        ..Authorisations::default()
    };
    for (source, removed) in [(nothing, 0), (later, 1)] {
        let (report, output) = convert(&source, target, authorised);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(conversion(&report).removed_annotations.len(), removed);
    }
}

/// `bytes` encrypted so that they open with a password alone, every object under the number it had:
/// no update can follow such a source, so the converter writes it whole (ADR 10388).
fn under_a_password(bytes: &[u8]) -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let source = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let mut assembly = Assembly::new(vec![&source]);
    let numbers: std::collections::BTreeSet<u32> = source.xref().object_numbers().collect();
    for number in numbers.into_iter().filter(|number| *number > 0) {
        assembly
            .copy(0, ObjectId::new(number, 0))
            .expect("it is taken");
    }
    assembly.set_root(ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 2, minor: 0 },
        Options::new(Form::of(&source)),
        &pdf_syntax::Protection {
            user_password: "reader",
            ..pdf_syntax::Protection::owner_only("owner")
        },
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("it is encrypted");
    out
}

/// A page that draws an image, object 14, and holds a link written in it, with `left` from object `at`
/// on: what an editor left behind, which nothing in the document leads to.
fn with_what_an_editor_left(at: usize, left: &[&str]) -> Vec<u8> {
    let mut objects = vec!["<< /Unused true >>".to_owned(); 8];
    for (object, body) in objects.iter_mut().skip(at.saturating_sub(6)).zip(left) {
        (*body).clone_into(object);
    }
    let image = "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
                 /BitsPerComponent 8 /Length 1";
    objects.push(String::from_utf8(stream(image, b"\x40")).expect("ascii"));
    let source = Conforming {
        page: "/Annots [<< /Type /Annot /Subtype /Link /Rect [10 10 50 50] /F 4 >>]".to_owned(),
        resources: "/XObject << /X0 14 0 R >>".to_owned(),
        contents: Some((String::new(), b"q 10 0 0 10 0 0 cm /X0 Do Q".to_vec())),
        objects,
        ..Conforming::default()
    }
    .build();
    under_a_password(&source)
}

/// **What an editor left behind costs the page nothing** (ISO 32000-2 §7.3.10 finds an object by its
/// number). A requirement fails at an object nothing leads to, and the file is written whole, where
/// another object has that number: the repair is not made to that one, whichever it is.
#[test]
fn an_object_nothing_leads_to_has_no_repair_made_to_another() {
    let target = Target::Four(Flavour::Plain);
    let undecodable = "<< /Filter /XXXDecode /Length 3 >>\nstream\nxyz\nendstream";
    let packet = "<< /Length 1 >>\nstream\nx\nendstream";
    let mut wrong = Vec::new();
    for at in 6..=12 {
        let owner = format!("<< /Metadata {} 0 R >>", at + 1);
        // The packet states neither its `/Type` nor its `/Subtype`, which is two places.
        for (row, left, places) in [
            (
                "file-structure/stream-filters-are-standard",
                vec![undecodable],
                1,
            ),
            (
                "metadata/metadata-streams-state-their-type",
                vec![owner.as_str(), packet],
                2,
            ),
        ] {
            let plan = super::annotation_flags::shipped("as-shown", target);
            let sinks = MemorySinks::new();
            let report = pdf_archive_convert::convert(
                &plan,
                &[&Source::with_password(
                    with_what_an_editor_left(at, &left),
                    pdf_transform::Secret::from("reader".to_owned()),
                )],
                &sinks,
                &Policy::default(),
                &Budget::default(),
            )
            .expect("the conversion applies");
            let decided = conversion(&report)
                .decided
                .iter()
                .find(|decided| decided.requirement == row)
                .map(|decided| (decided.places, decided.decision.clone()));
            let Some((_, output)) = sinks.into_outputs().pop() else {
                wrong.push(format!("{row} at {at}: refused, {decided:?}"));
                continue;
            };
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
            let page = pdf_model::Pages::new(&document)
                .get(0)
                .expect("a page")
                .dict;
            let resources = document.get_key(&page, "Resources");
            let named = document.get_key(resources.as_dict().expect("resources"), "XObject");
            let image = document.get_key(named.as_dict().expect("a table"), "X0");
            let image = image.as_stream().expect("a stream");
            let samples = document.decoded_stream_data(image);
            if samples.as_deref() != Some(&b"\x40"[..]) {
                wrong.push(format!("{row} at {at}: the image is {:?}", image.dict));
            }
            let expected = (places, Decision::Mechanical(Rewrite::WholeFileRewritten));
            if decided.as_ref() != Some(&expected) {
                wrong.push(format!("{row} at {at}: {decided:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

//! What a conversion writes for many holders of one thing is written once, or held to a budget
//! where the file gives it no place of its own (`doc/adr/9774`).

use pdf_syntax::object::Object;

use super::*;

/// The fonts of a page that each name `/BaseFont /Arial` through a descriptor of their own, with
/// no program, and all state `width` for the one letter they show.
fn unembedded_arials(fonts: usize, width: u32) -> Vec<u8> {
    let mut names = String::new();
    let mut shown = String::from("/CS0 cs 0 sc BT 10 100 Td ");
    let mut objects = Vec::new();
    for (font, id) in (6_usize..).step_by(2).take(fonts).enumerate() {
        let descriptor = id.saturating_add(1);
        write!(names, "/F{font} {id} 0 R ").expect("a string takes text");
        write!(shown, "/F{font} 12 Tf (A) Tj ").expect("a string takes text");
        objects.push(format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /Arial /FirstChar 65 /LastChar 65 \
             /Widths [{width}] /Encoding /WinAnsiEncoding /FontDescriptor {descriptor} 0 R >>"
        ));
        objects.push(
            "<< /Type /FontDescriptor /FontName /Arial /Flags 32 /FontBBox [-543 -303 1300 980] \
             /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 >>"
                .to_owned(),
        );
    }
    shown.push_str("ET");
    Conforming {
        resources: format!(
            "/Font << {names} >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
             [0.9505 1.0 1.089] >>] >>"
        ),
        contents: Some((String::new(), shown.into_bytes())),
        objects,
        ..Conforming::part_two()
    }
    .build()
}

/// The program streams a converted file's font descriptors name, and how many descriptors do.
fn programs(output: Vec<u8>) -> (BTreeSet<ObjectId>, usize) {
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let mut programs = BTreeSet::new();
    let mut descriptors = 0_usize;
    for number in 1..400 {
        let object = document.get(ObjectId::new(number, 0));
        let Some(dict) = object.as_dict() else {
            continue;
        };
        let named = ["FontFile", "FontFile2", "FontFile3"]
            .into_iter()
            .find_map(|key| dict.get(key).and_then(Object::as_reference));
        if let Some(program) = named {
            programs.insert(program);
            descriptors = descriptors.saturating_add(1);
        }
    }
    (programs, descriptors)
}

#[test]
fn descriptors_given_the_same_program_name_one_stream() {
    for fonts in [2, 40] {
        let source = unembedded_arials(fonts, 667);
        let (report, output) =
            convert(&source, Target::Two(Level::B), the_face_losses_authorised());
        let output = written(&report, output);
        for_verapdf(&format!("shared-face-{fonts}-2b.pdf"), &output);
        let held = holds(&output, Target::Two(Level::B));
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let (programs, descriptors) = programs(output);
        assert!(descriptors >= 1);
        assert_eq!(
            programs.len(),
            1,
            "{fonts} fonts, {descriptors} descriptors"
        );
    }
}

/// A file whose `pages` pages paint in `DeviceCMYK` and `DeviceRGB`, of which one
/// destination profile answers one, and inherit one resource dictionary of about
/// 70 000 bytes, written directly in the node above them.
fn inheriting_a_large_dictionary(pages: usize) -> Vec<u8> {
    let mut listed = String::new();
    for name in 0..5_000 {
        write!(listed, "/N{name} /Pattern ").expect("a string takes text");
    }
    let mut kids = String::new();
    let mut body = String::new();
    for id in (4..).take(pages) {
        write!(kids, "{id} 0 R ").expect("a string takes text");
        write!(
            body,
            "{id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 3 0 R >>\n\
             endobj\n"
        )
        .expect("a string takes text");
    }
    format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages \
         /Count {pages} /Kids [{kids}] /Resources << /ColorSpace << {listed} >> >> >>\nendobj\n\
         3 0 obj\n<< /Length 47 >>\nstream\n0 0 0 1 k 0 0 5 5 re f 1 0 0 rg 5 5 2 2 re f   \nendstream\nendobj\n{body}\
         trailer\n<< /Root 1 0 R >>\n"
    )
    .into_bytes()
}

/// Every page of a file inheriting one direct dictionary names one object holding it, the default
/// colour space written in it once. Each page a copy of its own would be 35 MB of them, past the
/// 32 MiB a conversion writes of copies.
#[test]
fn pages_inheriting_a_direct_dictionary_name_the_one_object_it_becomes() {
    let source = inheriting_a_large_dictionary(500);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = written(&report, output);
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    // What the file grows by is the two profiles and one dictionary, not five hundred of them.
    assert!(
        output.len() < source.len().saturating_add(4 << 20),
        "{} bytes from {}",
        output.len(),
        source.len()
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let mut named = BTreeSet::new();
    for page in pdf_model::Pages::new(&document).every() {
        let resources = page.expect("a page").dict.get("Resources").cloned();
        named.insert(
            resources
                .as_ref()
                .and_then(Object::as_reference)
                .expect("each page names the dictionary by reference"),
        );
    }
    assert_eq!(named.len(), 1, "one dictionary for five hundred pages");
}

/// The bound stands where the dictionary cannot be given a number: the pass numbers at most 2^18
/// dictionaries, and here the node holding this one holds more than that in a chain of actions.
#[test]
fn copies_of_a_dictionary_that_cannot_be_numbered_are_held_to_the_budget() {
    const ROW: &str = "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent";
    let many = format!("/Type /Pages /Next [{}]", "<<>>".repeat((1 << 18) + 1));
    let answered = |pages| {
        let source = String::from_utf8(inheriting_a_large_dictionary(pages))
            .expect("ASCII")
            .replace("/Type /Pages", &many)
            .into_bytes();
        let (report, _) = convert(&source, Target::Two(Level::B), Authorisations::default());
        decision(&report, ROW)
    };
    let refused = answered(500);
    let Decision::Refused(because) = &refused else {
        panic!("the copies are refused: {refused:?}");
    };
    assert!(because.sentence().contains("32 MiB"), "{because:?}");
    assert!(
        !matches!(answered(2), Decision::Refused(_)),
        "two pages' copies are within the budget"
    );
}

/// A fault of the node that holds the dictionary, a key stated twice, goes with the writing of it as
/// an object: the dictionary is numbered all the same, and what the file breached is still answered
/// and named.
#[test]
fn a_fault_beside_the_dictionary_is_named_and_does_not_keep_it_unnumbered() {
    let source = String::from_utf8(inheriting_a_large_dictionary(500))
        .expect("ASCII")
        .replace("/Type /Pages", "/Type /Pages /Type /Pages")
        .into_bytes();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = written(&report, output);
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        !matches!(
            decision(&report, "conformance/adheres-to-the-base-standard"),
            Decision::Refused(_)
        ),
        "the key stated twice is answered by name"
    );
}

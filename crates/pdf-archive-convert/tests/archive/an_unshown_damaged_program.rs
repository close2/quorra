//! A damaged font program no page shows text with leaves its font descriptor at the loss
//! `unshown-damaged-program` (`doc/questions/A2637`, `doc/adr/9815`).
//!
//! ISO 32000-2 §9.9 embeds a program "as data contained in a PDF stream object", so a stream whose
//! data stops part way holds the front of one. ISO 19005-2 section 6.2.11.4.1 asks for the
//! programs of the fonts used for rendering, and a font selected with `Tf` alone is not one.

use super::*;
use pdf_archive_convert::Configuration;
use pdf_archive_convert::profiles::SHIPPED;

const ROW: &str = "fonts/sfnt-programs-follow-their-format";
const LOST: Losses = Losses::one(Loss::UnshownDamagedProgram);

/// A page of `contents` naming two TrueType fonts, `/F1` and `/F2`, each with a descriptor of its
/// own over the one program object 10: Liberation Sans, stored and cut after 4096 bytes.
fn a_page(contents: &[u8]) -> Vec<u8> {
    a_page_with(contents, "", "", Packet::Identification)
}

/// [`a_page`] with entries of the catalog and of the page and a packet of its own. Object 11 is an
/// empty appearance.
pub(super) fn a_page_with(contents: &[u8], catalog: &str, page: &str, metadata: Packet) -> Vec<u8> {
    a_page_encoded("WinAnsiEncoding", contents, (catalog, page), metadata)
}

/// [`a_page_with`] whose fonts state `encoding`.
fn a_page_encoded(
    encoding: &str,
    contents: &[u8],
    (catalog, page): (&str, &str),
    metadata: Packet,
) -> Vec<u8> {
    let whole = cut_program::zlib_stored(LIBERATION_SANS);
    let cut = whole.get(..4096).expect("the face is far longer");
    let font = |descriptor: u32| {
        format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 32 \
             /LastChar 126 /Widths [{LIBERATION_SANS_ADVANCES}] /FontDescriptor {descriptor} 0 R \
             /Encoding /{encoding} >>"
        )
    };
    let descriptor = "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
                      /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
                      /CapHeight 716 /StemV 80 /FontFile2 10 0 R >>";
    Conforming {
        resources: "/Font << /F1 6 0 R /F2 7 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        catalog: catalog.to_owned(),
        page: page.to_owned(),
        metadata,
        contents: Some((String::new(), contents.to_vec())),
        objects: vec![
            font(8),
            font(9),
            descriptor.to_owned(),
            descriptor.to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!(
                    "/Filter /FlateDecode /Length {} /Length1 {}",
                    cut.len(),
                    LIBERATION_SANS.len()
                ),
                cut,
            ),
            stream("/Type /XObject /Subtype /Form /BBox [0 0 40 40]", b""),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// Every font descriptor of `bytes`, and how many state a program.
fn descriptors(bytes: &[u8]) -> (usize, usize) {
    let document = Document::open(bytes.to_vec()).expect("it opens");
    let found: Vec<bool> = document
        .xref()
        .object_numbers()
        .map(|number| document.get(document.defined_id(number)))
        .filter_map(|object| {
            let dictionary = object.as_dict()?;
            let kind = document.get_key(dictionary, "Type");
            (kind.as_name().map(pdf_syntax::object::Name::as_bytes) == Some(b"FontDescriptor"))
                .then(|| dictionary.get("FontFile2").is_some())
        })
        .collect();
    let naming = found.iter().filter(|names| **names).count();
    (found.len(), naming)
}

#[test]
fn a_selected_font_that_shows_nothing_loses_its_damaged_program() {
    let source = a_page(b"BT /F1 48 Tf ET");
    assert_eq!(descriptors(&source), (2, 2));
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(output.is_none(), "an unauthorised loss writes no file");
        let Decision::Unauthorised { losses, .. } = decision(&report, ROW) else {
            panic!("{:?}", decision(&report, ROW));
        };
        assert_eq!(losses, LOST);

        let authorised = Authorisations {
            unshown_damaged_program: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, target, authorised);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{}",
            holds(&output, target).render()
        );
        assert_eq!(
            descriptors(&output),
            (2, 0),
            "both descriptors stay and neither names the program"
        );
        let removed = &conversion(&report).unshown_programs_removed;
        assert_eq!(removed.len(), 1, "{removed:?}");
        assert_eq!((removed[0].object, removed[0].generation), (10, 0));
        assert_eq!(removed[0].fonts, [(6, 0), (7, 0)]);
        assert_eq!(removed[0].stage, "FlateDecode");
        assert!(removed[0].decoded > 0, "{removed:?}");
        // ISO 19005-2 section 6.6.6: the archive says what was taken, and not its report alone.
        let packet = String::from_utf8_lossy(&output).into_owned();
        assert!(packet.contains("unshown-damaged-program"), "in the history");
    }
}

/// A program another font shows text through is that font's, and ADR 2619's answer to the damaged
/// program of a rendered font stands: the font takes a whole face in its place. What is removed
/// afterwards is the program of the font no page shows alone.
#[test]
fn a_font_that_shows_text_takes_a_face_and_the_unshown_one_loses_the_program() {
    let source = a_page(b"/CS0 cs 0 sc BT /F1 48 Tf /F2 48 Tf 10 100 Td (Hi) Tj ET");
    let authorised = Authorisations {
        unshown_damaged_program: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    let conversion = conversion(&report);
    assert!(output.is_some(), "{}", conversion.render());
    let faced: Vec<&str> = conversion
        .substituted
        .iter()
        .map(|font| font.resource.as_str())
        .collect();
    assert_eq!(faced, ["F2"]);
    let removed = &conversion.unshown_programs_removed;
    assert_eq!(removed.len(), 1, "{removed:?}");
    assert_eq!(removed[0].fonts, [(6, 0)], "the font shown is not named");
}

/// ISO 19005-2 section 6.2.11.6 admits two encodings for a font that is not symbolic, and a document
/// holding such a program may state neither. A font no page shows text with selects no glyph under
/// any, so an admitted one is written although the program cannot be read.
#[test]
fn an_unshown_font_takes_an_admitted_encoding_though_its_program_is_damaged() {
    let source = a_page_encoded(
        "MacExpertEncoding",
        b"BT /F1 48 Tf ET",
        ("", ""),
        Packet::Identification,
    );
    let authorised = Authorisations {
        unshown_damaged_program: true,
        ..Authorisations::default()
    };
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    // The font no content stream selects leaves with its entry of the resources (ADR 8437).
    assert_eq!(descriptors(&output), (1, 0));
}

/// Text shown in rendering mode 3 paints nothing and is still text shown (ISO 32000-2 §9.3.6,
/// Table 104), so the font keeps its program.
#[test]
fn a_font_shown_invisibly_keeps_its_program() {
    let source = a_page(b"BT 3 Tr /F1 48 Tf 10 100 Td (Hi) Tj ET");
    let authorised = Authorisations {
        unshown_damaged_program: true,
        ..Authorisations::default()
    };
    let (report, _) = convert(&source, Target::Two(Level::B), authorised);
    assert_eq!(conversion(&report).unshown_programs_removed, []);
}

/// ISO 32000-2 §12.7.4.3 has a field's value drawn in the font its `/DA` names in the form's
/// `/DR`, which no content stream selects before the value changes. Such a font is not an unshown
/// one, whether the field's `/DA` names it or the form's `/DR` alone holds it.
#[test]
fn a_font_a_field_may_be_drawn_in_keeps_its_program() {
    let field = "/Annots [<< /Type /Annot /Subtype /Widget /FT /Tx /T (a) /F 4 /Rect [20 30 60 70] \
                 /DA (/F1 12 Tf 0 g) /AP << /N 11 0 R >> >>]";
    let authorised = Authorisations {
        unshown_damaged_program: true,
        ..Authorisations::default()
    };
    for (said, catalog, page) in [
        (
            "a font /DR holds",
            "/AcroForm << /Fields [] /DR << /Font << /F9 6 0 R >> >> >>",
            "",
        ),
        ("a font a /DA names in the page's resources", "", field),
        (
            "a font a /DA names in /DR",
            "/AcroForm << /Fields [] /DR << /Font << /F1 6 0 R >> >> >>",
            field,
        ),
    ] {
        let source = a_page_with(b"BT /F1 48 Tf ET", catalog, page, Packet::Identification);
        let (report, output) = convert(&source, Target::Two(Level::B), authorised);
        assert!(output.is_none(), "{said}: refused, as it was");
        let Decision::Refused(because) = decision(&report, ROW) else {
            panic!("{said}: {:?}", decision(&report, ROW));
        };
        assert!(
            because.sentence().contains("decodes only in part"),
            "{said}: {because:?}"
        );
        assert!(
            conversion(&report).unshown_programs_removed.is_empty(),
            "{said}"
        );
    }
}

/// The owner's A2637: the three profiles that convert the file, and every other that stops.
#[test]
fn each_shipped_profile_answers_as_the_owner_gave() {
    let source = a_page(b"BT /F1 48 Tf ET");
    let target = Target::Two(Level::B);
    for shipped in SHIPPED {
        let config = Configuration::read(shipped.text, target).expect("it reads");
        let plan = ArchivePlan {
            authorised: config.everywhere(),
            stopped: config.stopped(target),
            ..plan_from(shipped.text, target)
        };
        let (report, output) = convert_with_plan(&source, &plan);
        let converts = ["as-shown", "at-least-a-scan", "state-every-loss"].contains(&shipped.name);
        assert_eq!(
            output.is_some(),
            converts,
            "{}: {}",
            shipped.name,
            conversion(&report).render()
        );
    }
}

#[test]
fn a_font_that_leaves_with_its_photographed_page_is_no_loss_of_its_program() {
    // The loss is a program taken out of a descriptor the file keeps (ADR 9815). A picture of the
    // page takes the page's /Resources with it, so the output holds no such descriptor.
    let source = a_page(b"0 0 1 rg 10 10 30 30 re f 1 2 zz BT /F1 48 Tf ET");
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let authorised = Authorisations {
            text_as_image: true,
            page_as_image: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, target, authorised);
        let conversion = conversion(&report);
        let output = output.unwrap_or_else(|| panic!("{target}: {}", conversion.render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        assert_eq!(descriptors(&output), (0, 0), "{target}");
        assert!(conversion.unshown_programs_removed.is_empty(), "{target}");
        let packet = String::from_utf8_lossy(&output).into_owned();
        assert!(!packet.contains("unshown-damaged-program"), "{target}");
    }
}

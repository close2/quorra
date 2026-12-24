//! A `CIDFont` naming another collection than its `CMap` is restated as the `CMap`'s where its own
//! embedded CID-keyed program states the `CMap`'s registry and ordering, even where this reader
//! reads the collection (`doc/adr/8486`).
//!
//! ISO 32000-2 §9.7.4.2:
//!
//! > The CIDFont program identifies the character collection by a CIDSystemInfo dictionary, which
//! > should be copied into the PDF CIDFont dictionary.
//!
//! A CID-keyed CFF program states it in its Top DICT's `ROS`. The fixture's `CMap` states Adobe-Japan1, a
//! collection this reader holds a CID to Unicode table for, and its `CIDFont` states
//! Adobe-Identity, so ISO 19005-2 section 6.2.11.3.1 fails and ADR 2717's restatement, taken only
//! where nothing reads the collection, does not reach it.

use super::cid_cff_notdef_glyph::program_stating;
use super::{
    Authorisations, Because, Conforming, Decision, Level, Rewrite, Target, Verdict, conversion,
    convert, decision, holds, stream,
};

const ROW: &str = "fonts/cid-system-info-agrees-with-the-cmap";

/// A page showing CID 1 of a `Type0` font over an embedded `CMap` stating Adobe-Japan1, whose
/// `CIDFontType0` states Adobe-Identity and embeds a program whose `ROS` names `registry` and
/// `ordering`.
pub(super) fn a_page_whose_program_states(registry: &[u8], ordering: &[u8]) -> Vec<u8> {
    let program = program_stating(registry, ordering);
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo \
                << /Registry (Adobe) /Ordering (Japan1) /Supplement 6 >> def /CMapName /J def \
                /CMapType 1 def 1 begincodespacerange <0000> <FFFF> endcodespacerange 1 \
                begincidrange <0000> <0001> 0 endcidrange endcmap CMapName currentdict /CMap \
                defineresource pop end end";
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <0001> Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding 9 0 R /DescendantFonts [7 0 \
             R] >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F /CIDSystemInfo << /Registry \
             (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R /DW 600 \
             /W [1 [500]] >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /F /Flags 4 /FontBBox [0 0 800 800] \
             /ItalicAngle 0 /Ascent 800 /Descent 0 /CapHeight 700 /StemV 80 /FontFile3 10 0 R >>"
                .to_owned(),
            format!(
                "<< /Type /CMap /CMapName /J /CIDSystemInfo << /Registry (Adobe) /Ordering \
                 (Japan1) /Supplement 6 >> /Length {} >>\nstream\n{cmap}\nendstream",
                cmap.len()
            ),
        ],
        binary_objects: vec![stream(
            &format!("/Subtype /CIDFontType0C /Length {}", program.len()),
            &program,
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_cidfont_is_restated_as_the_collection_its_own_program_states() {
    let source = a_page_whose_program_states(b"Adobe", b"Japan1");
    assert!(
        holds(&source, Target::Two(Level::B))
            .failures()
            .any(|failed| failed.id == ROW),
        "the fixture fails the row"
    );
    for target in [
        Target::Two(Level::B),
        Target::Four(pdf_archive::Flavour::Plain),
    ] {
        let (report, output) = convert(&source, target, Authorisations::default());
        let decided = decision(&report, ROW);
        assert!(
            matches!(
                decided,
                Decision::Stated {
                    rewrite: Rewrite::CollectionRestated,
                    ..
                }
            ),
            "{decided:?}"
        );
        let output = output.unwrap_or_else(|| {
            panic!(
                "{:?}\n{:?}",
                conversion(&report).achieved,
                report.report.refused
            )
        });
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let written = pdf_syntax::Document::open(output.clone()).expect("the output opens");
        let info = written.get_key(
            written
                .get(pdf_syntax::object::ObjectId::new(7, 0))
                .as_dict()
                .expect("the CIDFont"),
            "CIDSystemInfo",
        );
        let ordering = info
            .as_dict()
            .and_then(|info| info.get("Ordering"))
            .and_then(pdf_syntax::object::Object::as_string)
            .map(<[u8]>::to_vec);
        assert_eq!(ordering.as_deref(), Some(&b"Japan1"[..]));
        // For veraPDF, the second reader of every archive fixture's output.
        if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
            let name = format!("collection-from-program-{target:?}.pdf");
            std::fs::write(std::path::Path::new(&directory).join(name), &output)
                .expect("the artifact is written");
        }
    }
}

#[test]
fn a_program_stating_the_cidfonts_collection_keeps_the_refusal() {
    // The program agrees with the CIDFont, not the CMap, so nothing the file states says the
    // CIDFont's entry is the mistake, and Adobe-Japan1 is read here.
    let source = a_page_whose_program_states(b"Adobe", b"Identity");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(
        matches!(
            decision(&report, ROW),
            Decision::Refused(Because::NotBuiltYet(why)) if !why.contains("names three collections")
        ),
        "{:?}",
        decision(&report, ROW)
    );
    assert!(output.is_none());
}

#[test]
fn a_program_stating_a_third_collection_keeps_the_refusal_and_says_so() {
    // The CMap states Adobe-Japan1, the CIDFont Adobe-Identity and the program Adobe-Korea1, as
    // veraPDF's part 4 pair does with other names: nothing in the standard ranks the three, and
    // the sentence names the third (ADR 8502).
    let source = a_page_whose_program_states(b"Adobe", b"Korea1");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(
        matches!(
            decision(&report, ROW),
            Decision::Refused(Because::NotBuiltYet(why)) if why.contains("names three collections")
        ),
        "{:?}",
        decision(&report, ROW)
    );
    assert!(output.is_none());
}

//! `doc/pdf-a-mitigations.md`'s `fonts/charset-lists-every-glyph-in-the-program` and
//! `fonts/cidset-lists-every-cid-in-the-program`, built by removal
//! (`Rewrite::DescriptorSetRemoved`), held to a descriptor whose set leaves out a glyph its own
//! program holds.
//!
//! ISO 19005-2 section 6.2.11.4.2 asks each set to be complete, and ISO 32000-1's Tables 122 and
//! 124, the edition part 2 rests on, make each entry optional and give its absence a meaning, so
//! removing an incomplete one loses nothing the program does not still state.

use super::*;

const CHARSET: &str = "fonts/charset-lists-every-glyph-in-the-program";
const CIDSET: &str = "fonts/cidset-lists-every-cid-in-the-program";

/// A PDF/A-2b page showing `AB` in a `Type1` font whose program is Foxit Serif's bare CFF and
/// whose descriptor's `/CharSet` names `A` and `B` alone, of the many glyphs the program defines.
fn a_type1_font_with_a_short_charset() -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (AB) Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type1 /BaseFont /FoxitSerif /FirstChar 65 /LastChar 66 \
             /Widths [722 667] /FontDescriptor 7 0 R >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /FoxitSerif /Flags 34 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /CharSet (/A/B) /FontFile3 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!("/Subtype /Type1C /Length {}", FOXIT_SERIF.len()),
            FOXIT_SERIF,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// A PDF/A-2b page showing CID 36 in a `Type0` font over an `Identity`-mapped `CIDFontType2`
/// whose program is Liberation Sans, its descriptor's `/CIDSet` marking CID 36 alone: under the
/// identity map every glyph the program holds is a CID present, so the set leaves most out.
fn a_cid_font_with_a_short_cid_set() -> Vec<u8> {
    let cid_set = [0_u8, 0, 0, 0, 0x08];
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <0024> Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
             /DescendantFonts [7 0 R] >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << \
             /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R \
             /DW 1000 /W [36 [667]] /CIDToGIDMap /Identity >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 4 /FontBBox [-543 -303 \
             1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 \
             /FontFile2 9 0 R /CIDSet 10 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
            stream(&format!("/Length {}", cid_set.len()), &cid_set),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The converted font's descriptor: object 6's own, or its descendant's where it is a `Type0`.
fn descriptor(bytes: &[u8]) -> pdf_syntax::object::Dictionary {
    let document =
        Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("the output opens");
    let font = document.get(ObjectId::new(6, 0));
    let font = font.as_dict().expect("a font");
    let font = match document.get_key(font, "DescendantFonts").as_array() {
        Some(descendants) => document.resolve(descendants.first().expect("a descendant")),
        None => pdf_syntax::object::Object::Dictionary(font.clone()),
    };
    document
        .get_key(font.as_dict().expect("a font"), "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("a descriptor")
}

#[test]
fn a_charset_that_leaves_out_a_glyph_of_the_program_is_removed() {
    let target = Target::Two(Level::B);
    let source = a_type1_font_with_a_short_charset();
    assert!(
        holds(&source, target)
            .failures()
            .any(|failed| failed.id == CHARSET),
        "the source fails the CharSet row"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    let conversion = conversion(&report);
    let output = output.unwrap_or_else(|| panic!("{}", conversion.render()));
    assert_eq!(
        decision(&report, CHARSET).rewrite(),
        Some(Rewrite::DescriptorSetRemoved)
    );
    let written = descriptor(&output);
    assert!(
        written.get("CharSet").is_none() && written.get("FontFile3").is_some(),
        "the set goes and the program stays: {written:?}"
    );
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn a_cid_set_that_leaves_out_a_cid_of_the_program_is_removed() {
    let target = Target::Two(Level::B);
    let source = a_cid_font_with_a_short_cid_set();
    assert!(
        holds(&source, target)
            .failures()
            .any(|failed| failed.id == CIDSET),
        "the source fails the CIDSet row"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    let conversion = conversion(&report);
    let output = output.unwrap_or_else(|| panic!("{}", conversion.render()));
    assert_eq!(
        decision(&report, CIDSET).rewrite(),
        Some(Rewrite::DescriptorSetRemoved)
    );
    let written = descriptor(&output);
    assert!(
        written.get("CIDSet").is_none() && written.get("FontFile2").is_some(),
        "the set goes and the program stays: {written:?}"
    );
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

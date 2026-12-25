//! Each reading of [`super`] against a hand-built dictionary, the breach and its absence side by
//! side; every expected value is the clause's sentence quoted on the function under test.

use super::*;
use crate::fixture::{document_of, font_dictionary};

#[test]
fn a_type0_font_whose_cmap_and_cid_font_name_different_orderings_disagrees() {
    let (document, font) = document_of(&[
        b"1 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /UniJIS-UCS2-H \
          /DescendantFonts [2 0 R] >>\nendobj",
        b"2 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F \
          /CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) /Supplement 0 >> >>\nendobj",
    ]);
    assert_eq!(collection_disagreements(&document, &font), ["Ordering"]);
}

#[test]
fn an_identity_cmap_admits_any_collection() {
    let (document, font) = document_of(&[
        b"1 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H \
          /DescendantFonts [2 0 R] >>\nendobj",
        b"2 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F \
          /CIDSystemInfo << /Registry (Mine) /Ordering (Own) /Supplement 0 >> >>\nendobj",
    ]);
    assert_eq!(collection_disagreements(&document, &font), [] as [&str; 0]);
    assert_eq!(undefined_cmap(&document, &font), None);
}

#[test]
fn a_cmap_named_outside_the_predefined_table_is_undefined() {
    let (document, font) = font_dictionary("/Encoding /MyOwnCMap-H");
    assert_eq!(undefined_cmap(&document, &font), None, "not a Type0 font");
    let (document, font) = document_of(&[
        b"1 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /MyOwnCMap-H \
          /DescendantFonts [] >>\nendobj",
    ]);
    assert_eq!(
        undefined_cmap(&document, &font).as_deref(),
        Some("MyOwnCMap-H")
    );
}

#[test]
fn an_embedded_type2_cid_font_owes_a_cid_to_gid_map() {
    let (document, font) = document_of(&[
        b"1 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /BaseFont /F /FontDescriptor 2 0 R >>\nendobj",
        b"2 0 obj\n<< /Type /FontDescriptor /FontName /F /Flags 4 /FontFile2 3 0 R >>\nendobj",
        b"3 0 obj\n<< /Length 4 >>\nstream\nabcd\nendstream\nendobj",
    ]);
    assert!(owes_a_cid_to_gid_map(&document, &font));
    assert_eq!(cid_to_gid_map(&document, &font), CidToGidMap::Absent);
}

#[test]
fn use_cmap_names_only_a_predefined_cmap() {
    let judged = |entry: &str, program: &str| {
        let (document, cmap) = document_of(&[format!(
            "1 0 obj\n<< /Type /CMap {entry} /Length {} >>\nstream\n{program}\nendstream\nendobj",
            program.len()
        )
        .as_bytes()]);
        let id = ObjectId::new(1, 0);
        let Object::Stream(stream) = document.get(id) else {
            unreachable!("object 1 is the stream: {cmap:?}");
        };
        use_cmap(&document, &stream)
    };
    let private = UseCMap::Unpredefined("Private-H".into());
    assert_eq!(judged("/UseCMap /Private-H", ""), private);
    assert_eq!(judged("/UseCMap /UniJIS-UCS2-H", ""), UseCMap::Permitted);
    // The operator builds on what it names whether or not the dictionary says so.
    assert_eq!(judged("", "/Private-H usecmap"), private);
    assert_eq!(judged("/UseCMap /H", "/Private-H usecmap"), private);
    assert_eq!(
        judged("", "/H usecmap /Private-H 1 def"),
        UseCMap::Permitted
    );
}

/// Table 115 and Table 118 require a `/CIDSystemInfo` of the `CIDFont` and of the embedded `CMap`,
/// and Table 114 its three entries; an identity `CMap` leaves nothing to compare.
#[test]
fn a_side_that_states_no_collection_is_named() {
    let omitted = |encoding: &str, info: &str| {
        let (document, font) = document_of(&[
            format!(
                "1 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding {encoding} \
                 /DescendantFonts [2 0 R] >>\nendobj"
            )
            .as_bytes(),
            format!(
                "2 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F {info} >>\nendobj"
            )
            .as_bytes(),
            b"3 0 obj\n<< /Type /CMap /CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) >> \
              /Length 0 >>\nstream\n\nendstream\nendobj",
        ]);
        collection_omissions(&document, &font)
    };
    let whole = "/CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) /Supplement 0 >>";
    assert_eq!(omitted("/Identity-H", ""), []);
    assert_eq!(omitted("/GBK-EUC-H", whole), []);
    assert_eq!(
        omitted("/GBK-EUC-H", ""),
        [(CollectionSide::CidFont, "CIDSystemInfo")]
    );
    assert_eq!(
        omitted("3 0 R", whole),
        [(CollectionSide::CMap, "Supplement")]
    );
}

/// What [`use_cmap`] makes of a `CMap` whose program builds on `parent` with `usecmap` and whose
/// `/UseCMap` is the stream carrying `parent`, that stream's dictionary naming it as `/CMapName`
/// (or naming nothing, for `None`).
fn building_on_a_stream_named(parent: Option<&str>) -> UseCMap {
    let usecmap = parent.map_or_else(String::new, |name| format!("/{name} usecmap"));
    let named = parent.map_or_else(String::new, |name| format!("/CMapName /{name} "));
    let child = format!(
        "1 0 obj\n<< /Type /CMap /CMapName /Adobe-Korea1-2 /UseCMap 2 0 R /Length {} >>\n\
         stream\n{usecmap}\nendstream\nendobj",
        usecmap.len()
    );
    let parent =
        format!("2 0 obj\n<< /Type /CMap {named}/Length 0 >>\nstream\n\nendstream\nendobj");
    let (document, _) = document_of(&[child.as_bytes(), parent.as_bytes()]);
    let Object::Stream(cmap) = document.get(ObjectId::new(1, 0)) else {
        unreachable!("object 1 is the child's stream");
    };
    use_cmap(&document, &cmap)
}

/// The TWG's `A025-pdfa2-pass-a` and `A025-pdfa2-fail-a` in miniature. ISO 32000-2 §9.7.5.4 a)
/// makes the `/UseCMap` entry identify the `CMap` the program's `usecmap` names, and Table 118's
/// `/CMapName` is the name of the `CMap` a stream carries, so a stream named `KSCms-UHC-H` is that
/// predefined `CMap` (Table 116) and one named `Adobe-Custom-1`, or naming nothing, is not.
#[test]
fn a_use_cmap_stream_is_the_cmap_its_name_identifies() {
    assert_eq!(
        building_on_a_stream_named(Some("KSCms-UHC-H")),
        UseCMap::Permitted
    );
    assert_eq!(
        building_on_a_stream_named(Some("Adobe-Custom-1")),
        UseCMap::Embedded
    );
    assert_eq!(building_on_a_stream_named(None), UseCMap::Embedded);
}

#[test]
fn an_embedded_cmap_whose_dictionary_and_program_state_different_write_modes() {
    let (document, _) = document_of(&[
        b"1 0 obj\n<< /Type /CMap /CMapName /X /WMode 1 /Length 52 >>\nstream\n\
          /WMode 0 def\n1 begincodespacerange <00> <FF> endcodespacerange\n\
          endstream\nendobj",
    ]);
    let Object::Stream(stream) = document.get(ObjectId {
        number: 1,
        generation: 0,
    }) else {
        panic!("object 1 is the CMap stream");
    };
    assert_eq!(write_modes(&document, &stream), Some((1, 0)));
}

#[test]
fn a_non_symbolic_truetype_font_names_a_standard_encoding() {
    let (document, font) = document_of(&[
        b"1 0 obj\n<< /Type /Font /Subtype /TrueType /BaseFont /F /FontDescriptor 2 0 R \
          /Encoding << /BaseEncoding /StandardEncoding /Differences [32 /space /myglyph] >> >>\nendobj",
        b"2 0 obj\n<< /Type /FontDescriptor /FontName /F /Flags 32 >>\nendobj",
    ]);
    assert_eq!(
        non_symbolic_truetype_encoding(&document, &font),
        Some(TrueTypeEncoding::Other("StandardEncoding".into()))
    );
    assert_eq!(unlisted_differences(&document, &font), ["myglyph"]);
    assert_eq!(
        to_unicode_owed(&document, &font, &[]),
        ToUnicodeOwed::No,
        "a non-symbolic TrueType font is exempt"
    );
}

#[test]
fn a_symbolic_truetype_font_states_no_encoding_and_owes_a_to_unicode() {
    let (document, font) = document_of(&[
        b"1 0 obj\n<< /Type /Font /Subtype /TrueType /BaseFont /F /FontDescriptor 2 0 R \
          /Encoding /StandardEncoding >>\nendobj",
        b"2 0 obj\n<< /Type /FontDescriptor /FontName /F /Flags 4 >>\nendobj",
    ]);
    assert!(symbolic_truetype_states_encoding(&document, &font));
    assert_eq!(non_symbolic_truetype_encoding(&document, &font), None);
    assert_eq!(to_unicode_owed(&document, &font, &[]), ToUnicodeOwed::Owed);
}

#[test]
fn a_type0_font_over_an_exempt_collection_owes_no_to_unicode() {
    let objects: [&[u8]; 2] = [
        b"1 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H \
          /DescendantFonts [2 0 R] >>\nendobj",
        b"2 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F \
          /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 0 >> >>\nendobj",
    ];
    let (document, font) = document_of(&objects);
    assert_eq!(
        to_unicode_owed(&document, &font, &["Japan1"]),
        ToUnicodeOwed::No
    );
    assert_eq!(to_unicode_owed(&document, &font, &[]), ToUnicodeOwed::Owed);
}

#[test]
fn a_to_unicode_cmap_mapping_a_code_to_the_byte_order_mark_is_unusable() {
    let (document, font) = document_of(&[
        b"1 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /F /ToUnicode 2 0 R >>\nendobj",
        b"2 0 obj\n<< /Length 62 >>\nstream\n\
          2 beginbfchar\n<01> <FEFF>\n<02> <0041>\nendbfchar\n\
          endstream\nendobj",
    ]);
    assert_eq!(
        unusable_to_unicode_values(&document, &font),
        [(1, '\u{FEFF}')]
    );
    assert_eq!(to_unicode_owed(&document, &font, &[]), ToUnicodeOwed::No);
}

/// ISO 32000-2 Table 118: a `CMap` with a `/UseCMap` "shall specify only the character mappings that
/// differ from the referenced `CMap`", so a forbidden value of the base's is one the pair specifies,
/// and one the referencing map replaces is not.
#[test]
fn a_forbidden_value_of_the_map_a_to_unicode_is_based_on_counts_unless_it_is_replaced() {
    for (own, wanted) in [
        ("<02> <0042>", vec![(1, '\u{0}')]),
        ("<01> <0041>", Vec::new()),
    ] {
        let own = format!("1 beginbfchar\n{own}\nendbfchar\n");
        let own = format!(
            "2 0 obj\n<< /UseCMap 3 0 R /Length {} >>\nstream\n{own}endstream\nendobj",
            own.len()
        );
        let (document, font) = document_of(&[
            b"1 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /F /ToUnicode 2 0 R >>\nendobj",
            own.as_bytes(),
            b"3 0 obj\n<< /Length 39 >>\nstream\n\
              1 beginbfrange\n<01> <01> <0000>\nendbfrange\n\
              endstream\nendobj",
        ]);
        assert_eq!(
            unusable_to_unicode_values(&document, &font),
            wanted,
            "{own}"
        );
    }
}

/// ISO 32000-2 §9.10.3 lets a `/ToUnicode` be based on a published map by its name. That map states
/// U+0000 for CIDs of its own (`Adobe-KR-UCS2`), and a file naming it has specified no such value.
#[test]
fn a_published_map_a_to_unicode_is_based_on_specifies_no_value_of_the_files() {
    let held = ["Japan1", "GB1", "CNS1", "Korea1", "KR"]
        .into_iter()
        .filter_map(|ordering| crate::predefined::cid_to_unicode("Adobe", ordering))
        .map(|map| {
            let states = map.own_mappings().any(|mapping| {
                matches!(mapping, Mapping::Single { text, .. } if text.contains(UNUSABLE_VALUES))
            });
            let based = ToUnicode::parse_on(b"1 beginbfchar <0001> <0041> endbfchar", Some(map));
            assert_eq!(unusable_values(&based), []);
            states
        })
        .collect::<Vec<_>>();
    assert!(held.contains(&true), "the case this is about: {held:?}");
}

/// ISO 19005-2 section 6.2.11.7.2's first exemption is a font that uses a predefined encoding,
/// and ISO 32000-1 section 9.10.2 states that route apart from "an encoding whose Differences array
/// includes only character names taken from the Adobe standard Latin character set and the set
/// of named characters in the Symbol font": an encoding dictionary over `WinAnsiEncoding` whose
/// `/Differences` names a glyph is the second kind, so it is settled by the names, not excused by
/// its base. `029016`'s Type 3 fonts are this shape (ADR 5885).
#[test]
fn a_differences_array_over_a_predefined_base_is_not_the_predefined_encoding() {
    for (encoding, expected) in [
        ("/WinAnsiEncoding", ToUnicodeOwed::No),
        ("<< /BaseEncoding /MacRomanEncoding >>", ToUnicodeOwed::No),
        (
            "<< /BaseEncoding /WinAnsiEncoding /Differences [] >>",
            ToUnicodeOwed::No,
        ),
        (
            "<< /BaseEncoding /WinAnsiEncoding /Differences [65 /C65] >>",
            ToUnicodeOwed::ByReferencedGlyphNames,
        ),
    ] {
        for subtype in ["Type1", "Type3"] {
            let object = format!(
                "1 0 obj\n<< /Type /Font /Subtype /{subtype} /BaseFont /F /Encoding {encoding} >>\nendobj"
            );
            let (document, font) = document_of(&[object.as_bytes()]);
            assert_eq!(
                to_unicode_owed(&document, &font, &[]),
                expected,
                "a {subtype} font whose /Encoding is {encoding}"
            );
        }
    }
}

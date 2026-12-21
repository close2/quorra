//! A `/UseCMap` chain that names a map already in it (review 2492's U14; the walk is review 2498's
//! construction C2, ADR 4395).
//!
//! §9.10.3's `/UseCMap` names "another `ToUnicode` `CMap`" a map builds on, and §9.7.5.3's names
//! the `CMap` an `/Encoding` builds on. A chain that returns to a map in it builds on nothing the
//! clause describes. It was followed by depth alone, four levels, so a stream naming itself was
//! decoded five times, and the `/ToUnicode` reported as past a bound with a map of five copies of
//! itself: the wrong defect, and the work four times over.
//!
//! And a `/ToUnicode` that does not read for want of its bytes or its base (review 2492's U13,
//! ADR 9127): a stream whose filter refuses it, or a `/UseCMap` naming no published map, was read
//! as no map with nothing said, so the report could not tell it from an absent entry.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not open is a broken test, and saying so is its failure"
)]

use pdf_syntax::{Document, ObjectId};

/// A file whose objects are `bodies`, numbered from 1, read by the cross-reference scan.
fn document(bodies: &[Vec<u8>]) -> Document {
    let mut pdf = b"%PDF-1.7\n".to_vec();
    for (number, body) in (1_u32..).zip(bodies) {
        pdf.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    pdf.extend_from_slice(b"%%EOF\n");
    Document::open(pdf).expect("a scan finds the objects")
}

/// A `ToUnicode` `CMap` stream mapping code 41 to `A`, with `entries` in its dictionary.
fn to_unicode_stream(entries: &str) -> Vec<u8> {
    let data = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
                1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
                1 beginbfchar\n<41> <0041>\nendbfchar\n\
                endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";
    let mut bytes = format!("<< {entries} /Length {} >>\nstream\n", data.len()).into_bytes();
    bytes.extend_from_slice(data.as_bytes());
    bytes.extend_from_slice(b"\nendstream");
    bytes
}

/// A `/ToUnicode` whose `/UseCMap` is itself: read once, its code mapped once, and logged as the
/// cycle it is rather than as past a bound.
#[test]
fn a_to_unicode_building_on_itself_is_read_once_and_named_a_cycle() {
    let document = document(&[
        b"<< /Type /Font /Subtype /Type1 /BaseFont /F /ToUnicode 2 0 R >>".to_vec(),
        to_unicode_stream("/UseCMap 2 0 R"),
    ]);
    let dict = document
        .get(ObjectId::new(1, 0))
        .as_dict()
        .cloned()
        .expect("the font is a dictionary");
    let map = pdf_font::to_unicode(&document, &dict);
    assert_eq!(map.char_for(0x41_u32), Some('A'));
    assert_eq!(map.mappings().count(), 1, "one map, not five copies of it");
    let names: Vec<_> = document
        .repairs()
        .iter()
        .map(|repair| repair.class.name)
        .collect();
    assert!(
        names.contains(&"font/to-unicode-use-cmap-cycle"),
        "{names:?}"
    );
    assert!(
        !names.contains(&"font/to-unicode-past-a-bound"),
        "{names:?}"
    );
    assert_eq!(document.cuts(), Vec::new());
}

/// A chain six long, none naming itself, is a depth cut at the fifth map, on the channel.
#[test]
fn a_to_unicode_chain_past_the_depth_is_a_cut() {
    let mut bodies =
        vec![b"<< /Type /Font /Subtype /Type1 /BaseFont /F /ToUnicode 2 0 R >>".to_vec()];
    for number in 2_u32..=7 {
        let next = number.saturating_add(1);
        bodies.push(if number < 7 {
            to_unicode_stream(&format!("/UseCMap {next} 0 R"))
        } else {
            to_unicode_stream("")
        });
    }
    let document = document(&bodies);
    let dict = document
        .get(ObjectId::new(1, 0))
        .as_dict()
        .cloned()
        .expect("the font is a dictionary");
    let map = pdf_font::to_unicode(&document, &dict);
    assert_eq!(map.char_for(0x41_u32), Some('A'));
    let cuts: Vec<_> = document
        .cuts()
        .iter()
        .map(|cut| (cut.bound.name, cut.spent, cut.limit))
        .collect();
    assert_eq!(cuts, [("font/cmap-chain-depth", 6, 5)]);
}

/// The repair classes `document` has logged, by name.
fn logged(document: &Document) -> Vec<&'static str> {
    document
        .repairs()
        .iter()
        .map(|repair| repair.class.name)
        .collect()
}

/// The font dictionary at object 1.
fn font(document: &Document) -> pdf_syntax::Dictionary {
    document
        .get(ObjectId::new(1, 0))
        .as_dict()
        .cloned()
        .expect("the font is a dictionary")
}

/// A `/ToUnicode` stream stating `/FlateDecode` over bytes that do not inflate is read as no map
/// and logged as not decoded, not as absent and not as damaged.
#[test]
fn a_to_unicode_that_does_not_inflate_is_named_not_decoded() {
    let junk = b"this is not a deflate stream";
    let mut stream = format!(
        "<< /Filter /FlateDecode /Length {} >>\nstream\n",
        junk.len()
    )
    .into_bytes();
    stream.extend_from_slice(junk);
    stream.extend_from_slice(b"\nendstream");
    let document = document(&[
        b"<< /Type /Font /Subtype /Type1 /BaseFont /F /ToUnicode 2 0 R >>".to_vec(),
        stream,
    ]);
    let map = pdf_font::to_unicode(&document, &font(&document));
    assert_eq!(map.mappings().count(), 0, "no map came out");
    let names = logged(&document);
    assert!(names.contains(&"font/to-unicode-not-decoded"), "{names:?}");
    assert!(!names.contains(&"font/to-unicode-damaged"), "{names:?}");
}

/// A base in the chain that does not decode: the map's own mapping is kept, and the chain is
/// logged as reaching a stream that did not decode.
#[test]
fn a_base_that_does_not_inflate_is_named_and_the_map_kept() {
    let junk = b"neither is this";
    let mut base = format!(
        "<< /Filter /FlateDecode /Length {} >>\nstream\n",
        junk.len()
    )
    .into_bytes();
    base.extend_from_slice(junk);
    base.extend_from_slice(b"\nendstream");
    let document = document(&[
        b"<< /Type /Font /Subtype /Type1 /BaseFont /F /ToUnicode 2 0 R >>".to_vec(),
        to_unicode_stream("/UseCMap 3 0 R"),
        base,
    ]);
    let map = pdf_font::to_unicode(&document, &font(&document));
    assert_eq!(map.char_for(0x41_u32), Some('A'));
    let names = logged(&document);
    assert!(names.contains(&"font/to-unicode-not-decoded"), "{names:?}");
}

/// A `/UseCMap` naming no map this binary carries: the map's own mapping is kept and the name is
/// logged as unknown; one of Adobe's published maps is not.
#[test]
fn a_use_cmap_naming_no_published_map_is_named() {
    let unknown = document_of_base("/UseCMap /No-Such-UCS2");
    let map = pdf_font::to_unicode(&unknown, &font(&unknown));
    assert_eq!(map.char_for(0x41_u32), Some('A'));
    let names = logged(&unknown);
    assert!(
        names.contains(&"font/to-unicode-use-cmap-unknown"),
        "{names:?}"
    );

    let published = document_of_base("/UseCMap /Adobe-Japan1-UCS2");
    let names = logged(&published);
    assert!(
        !names.contains(&"font/to-unicode-use-cmap-unknown"),
        "{names:?}"
    );
}

/// A font whose `/ToUnicode` is [`to_unicode_stream`] with `entries`, read once.
fn document_of_base(entries: &str) -> Document {
    let document = document(&[
        b"<< /Type /Font /Subtype /Type1 /BaseFont /F /ToUnicode 2 0 R >>".to_vec(),
        to_unicode_stream(entries),
    ]);
    let _ = pdf_font::to_unicode(&document, &font(&document));
    document
}

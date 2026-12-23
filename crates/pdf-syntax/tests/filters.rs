//! §7.4's two structural rules: a filter array is a pipeline, and a predictor is part of it.
//!
//! The individual codecs are checked beside themselves in `filter.rs`, and `lzw.rs` checks one
//! of them against ninety-six corpus encodings of a single image. What has no home there is the
//! *chaining*: which order the stages run in, which `/DecodeParms` each one gets, and that a
//! predictor is undone inside the decode rather than left for a caller. The last of those is
//! trap 4's own archetype — the code once called it "the caller's responsibility" and then did
//! not, and every modern PDF failed with a misleading `/Root is not a dictionary`.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that does not decode should fail loudly, and every fixture \
              here is a few hundred bytes, so no offset or index can overflow"
)]

use std::fmt::Write as _;

use pdf_syntax::{Document, FilterRefusal, MalformedChain, StreamRefusal};

/// A one-page document whose object 4 is a stream with the given dictionary entries and data.
fn document_with_stream(entries: &str, data: &[u8]) -> Document {
    // Section 7.5.2 requires a binary comment when stream data contains binary bytes.
    let header = "%PDF-1.7\n%\u{80}\u{81}\u{82}\u{83}\n";
    let head = format!(
        "{header}\
         1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << >> >>\nendobj\n\
         4 0 obj\n<< {entries} /Length {} >>\nstream\n",
        data.len()
    );

    // The stream's data is binary, so the file is assembled as bytes; every object but the
    // last is a chunk of `head`, and object 1 begins after the header and binary comment.
    let mut bytes = Vec::new();
    let mut offsets = vec![header.len()];
    let chunks: Vec<&str> = head.split_inclusive("endobj\n").collect();
    for chunk in &chunks {
        if !bytes.is_empty() {
            offsets.push(bytes.len());
        }
        bytes.extend_from_slice(chunk.as_bytes());
    }
    bytes.extend_from_slice(data);
    bytes.extend_from_slice(b"\nendstream\nendobj\n");

    let table_at = bytes.len();
    let size = offsets.len() + 1;
    let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(table, "{offset:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table_at}\n%%EOF\n"
    );
    bytes.extend_from_slice(table.as_bytes());

    Document::open(bytes).expect("the fixture is a valid PDF")
}

/// The decoded bytes of object 4.
fn decoded(document: &Document) -> Vec<u8> {
    let object = document.get(pdf_syntax::ObjectId {
        number: 4,
        generation: 0,
    });
    let stream = object.as_stream().expect("object 4 is a stream").clone();
    document
        .decoded_stream_data(&stream)
        .expect("every filter in the fixture is supported")
        .to_vec()
}

/// ISO 32000-2 §7.4.1: an array of filters is a pipeline, decoded in the order written.
///
/// > Filters may be cascaded to form a pipeline that passes the stream through two or more
/// > decoding transformations in sequence.
///
/// The fixture is `ASCII85` around `Flate`, which is the combination the clause's own examples
/// use and the only one whose stages are not commutative in an obvious way: run the other way
/// round, neither stage can consume what it is handed. So the test is not that the answer is
/// right so much as that there *is* one — and the assertion on the text is what stops a reader
/// that decodes only the first stage from passing.
#[test]
fn a_filter_array_is_a_pipeline_decoded_in_the_order_written() {
    // "the quick brown fox" deflated, then ASCII85-encoded.
    let flated = deflate(b"the quick brown fox");
    let encoded = ascii85(&flated);

    let document = document_with_stream("/Filter [/ASCII85Decode /FlateDecode]", &encoded);
    assert_eq!(
        decoded(&document),
        b"the quick brown fox",
        "both stages must run, in the order the array gives them"
    );
}

/// ISO 32000-2 §7.4.1: each stage takes its own entry of a `/DecodeParms` array.
///
/// > Some filters may take parameters to control how they operate. These optional parameters
/// > shall be specified by the DecodeParms entry in the stream's dictionary
///
/// The array form is what this pins: `/DecodeParms [null <</Predictor 12 …>>]` gives the
/// predictor to the *second* filter, and a reader that takes the array's first entry, or the
/// whole array, applies no predictor and hands back PNG-filtered rows — numbers that are
/// plausible and all wrong.
#[test]
fn each_stage_takes_its_own_entry_of_a_decodeparms_array() {
    // Two rows of four bytes under PNG filter type 2 (Up): the first row is the data itself
    // and the second is its difference from the first.
    let rows: Vec<u8> = vec![2, 10, 20, 30, 40, 2, 1, 1, 1, 1];
    let encoded = ascii85(&deflate(&rows));

    let document = document_with_stream(
        "/Filter [/ASCII85Decode /FlateDecode] \
         /DecodeParms [null << /Predictor 12 /Colors 1 /BitsPerComponent 8 /Columns 4 >>]",
        &encoded,
    );
    assert_eq!(
        decoded(&document),
        vec![10, 20, 30, 40, 11, 21, 31, 41],
        "the predictor belongs to the second filter and is undone inside the decode"
    );
}

/// Object 4's decode, refused or not, as `decoded_stream_data_reported` answers it.
fn reported(document: &Document) -> Result<Vec<u8>, StreamRefusal> {
    let object = document.get(pdf_syntax::ObjectId {
        number: 4,
        generation: 0,
    });
    let stream = object.as_stream().expect("object 4 is a stream").clone();
    document
        .decoded_stream_data_reported(&stream)
        .map(|decoded| decoded.data.to_vec())
}

/// ISO 32000-2 Table 8: an entry of a type or a value the table does not admit is refused by
/// name, never read as its default (ADR 3273).
///
/// `/Predictor` is an integer from Table 10 (1, 2, 10 to 15); `/Colors` is "1 or greater";
/// `/BitsPerComponent`'s "Valid values are 1, 2, 4, 8, and (PDF 1.5) 16"; `/Columns` is a number
/// of samples in a row; `/EarlyChange` is 0 or 1. The control states each in the table's form.
#[test]
fn a_table_8_entry_the_table_does_not_admit_is_refused_by_name() {
    let rows: Vec<u8> = vec![2, 10, 20, 30, 40, 2, 1, 1, 1, 1];
    let encoded = deflate(&rows);
    let control = document_with_stream(
        "/Filter /FlateDecode \
         /DecodeParms << /Predictor 12 /Colors 1 /BitsPerComponent 8 /Columns 4 >>",
        &encoded,
    );
    assert_eq!(reported(&control), Ok(vec![10, 20, 30, 40, 11, 21, 31, 41]));
    // §7.3.3: a real of integral value where an integer is expected is that integer (ADR 9716).
    let as_reals = document_with_stream(
        "/Filter /FlateDecode \
         /DecodeParms << /Predictor 12.0 /Colors 1.0 /BitsPerComponent 8.0 /Columns 4.0 >>",
        &encoded,
    );
    assert_eq!(reported(&as_reals), reported(&control));

    for (parms, key) in [
        ("/Predictor 12.5 /Columns 4", "Predictor"),
        ("/Predictor 3 /Columns 4", "Predictor"),
        ("/Predictor 0", "Predictor"),
        ("/Predictor 12 /Colors -1 /Columns 4", "Colors"),
        ("/Predictor 12 /Colors 1.5 /Columns 4", "Colors"),
        (
            "/Predictor 12 /BitsPerComponent -8 /Columns 4",
            "BitsPerComponent",
        ),
        ("/Predictor 12 /Columns 0", "Columns"),
        ("/Predictor 12 /Columns /Four", "Columns"),
    ] {
        let document = document_with_stream(
            &format!("/Filter /FlateDecode /DecodeParms << {parms} >>"),
            &encoded,
        );
        assert_eq!(
            reported(&document),
            Err(StreamRefusal::Filter {
                name: "FlateDecode".to_owned(),
                why: FilterRefusal::Parameter { key },
            }),
            "{parms}"
        );
    }

    // `/EarlyChange` is `LZWDecode`'s; the data is never reached, so any bytes will do.
    let lzw = document_with_stream(
        "/Filter /LZWDecode /DecodeParms << /EarlyChange 2 >>",
        b"\x80",
    );
    assert_eq!(
        reported(&lzw),
        Err(StreamRefusal::Filter {
            name: "LZWDecode".to_owned(),
            why: FilterRefusal::Parameter { key: "EarlyChange" },
        })
    );
}

/// ISO 32000-2 Table 5: one `/DecodeParms` dictionary over a longer chain belongs to the one
/// filter Table 6 gives parameters, and is refused where two or more take them (ADR 3274).
///
/// "If there are multiple filters and any of the filters has parameters set to nondefault
/// values, `DecodeParms` shall be an array", so the single dictionary is malformed and its reading
/// is this reader's: in `[/ASCII85Decode /FlateDecode]` only `FlateDecode` can take it, and in
/// `[/FlateDecode /FlateDecode]` the file has not said which stage it is.
#[test]
fn one_parameter_dictionary_over_a_chain_belongs_to_the_one_filter_that_takes_parameters() {
    let rows: Vec<u8> = vec![2, 10, 20, 30, 40, 2, 1, 1, 1, 1];
    let parms = "/DecodeParms << /Predictor 12 /Columns 4 >>";
    let owned = document_with_stream(
        &format!("/Filter [/ASCII85Decode /FlateDecode] {parms}"),
        &ascii85(&deflate(&rows)),
    );
    assert_eq!(reported(&owned), Ok(vec![10, 20, 30, 40, 11, 21, 31, 41]));

    let shared = document_with_stream(
        &format!("/Filter [/FlateDecode /FlateDecode] {parms}"),
        &deflate(&deflate(&rows)),
    );
    assert_eq!(
        reported(&shared),
        Err(StreamRefusal::Chain(MalformedChain::SharedParms))
    );

    let entry = document_with_stream(
        "/Filter [/ASCII85Decode /FlateDecode] /DecodeParms [null 12]",
        &ascii85(&deflate(&rows)),
    );
    assert_eq!(
        reported(&entry),
        Err(StreamRefusal::Chain(MalformedChain::ParmsEntry {
            index: 1
        }))
    );
}

/// ISO 32000-2 §7.4.4.4: the PNG group's filter type is per row, not per stream.
///
/// > lists the five basic PNG predictor algorithms (and a sixth that chooses the optimum
/// > predictor function separately for each row)
///
/// `/Predictor` says only *that* the data is PNG-predicted; ISO/IEC 15948 puts a type byte in
/// front of every row, and the five types are chosen independently. A reader that applies the
/// declared value to every row gets the first row right and every row after it wrong, which on
/// a cross-reference stream is a table of fabricated byte offsets.
#[test]
fn each_png_row_carries_its_own_filter_type() {
    // Four rows of three bytes: None, Sub, Up, Average — four of the five types, each
    // encoding the same row `[7, 8, 9]` from a different predecessor.
    let data: Vec<u8> = vec![
        0, 7, 8, 9, // None: the bytes as they are
        1, 7, 1, 1, // Sub: each byte less the one before it
        2, 0, 0, 0, // Up: no change from the row above
        3, 4, 1, 1, // Average: each byte less floor((left + above) / 2)
    ];
    let undone = pdf_syntax::filter::apply_predictor(&data, 15, 1, 8, 3)
        .expect("a PNG predictor over three columns");
    assert_eq!(
        &*undone,
        &[7, 8, 9, 7, 8, 9, 7, 8, 9, 7, 8, 9],
        "every row must be undone by the type it carries"
    );
}

/// ISO 32000-2 §7.4.4.4: TIFF Predictor 2 is a horizontal difference and carries no type byte.
///
/// > The first, the TIFF group, shall be the single function that is Predictor 2 as defined in
/// > the Adobe TIFF Revision 6.0 specification.
///
/// The other half of the clause, and the one whose shape differs: there is no per-row byte, so
/// a reader that treats a 2 as though it were a PNG code eats a data byte from every row.
#[test]
fn the_tiff_predictor_is_a_horizontal_difference_with_no_type_byte() {
    let data: Vec<u8> = vec![10, 5, 5, 100, 1, 1];
    let undone = pdf_syntax::filter::apply_predictor(&data, 2, 1, 8, 3)
        .expect("TIFF Predictor 2 over three columns");
    assert_eq!(&*undone, &[10, 15, 20, 100, 101, 102]);
}

/// ISO 32000-2 §7.4.4.4: at sixteen bits the TIFF predictor adds *components*, not bytes.
///
/// > The TIFF function group shall predict each colour component from the prior instance of
/// > that component, taking into account the number of bits per component and components per
/// > sample.
///
/// Two colours, two columns, each component two bytes most significant first ("packed into bytes
/// from high-order to low-order bits"). The second pixel's differences are chosen so that the
/// first colour's low byte carries into its high byte (`0x01FF + 0x0001 = 0x0200`) and the
/// second's wraps modulo 2^16 (`0xFFFF + 0x0002 = 0x0001`): a byte-wise sum gives `0x0100` and
/// `0xFF01`, and a decoder that leaves the data alone gives the differences back.
#[test]
fn the_tiff_predictor_adds_sixteen_bit_components_with_their_carry() {
    let data: Vec<u8> = vec![0x01, 0xFF, 0xFF, 0xFF, 0x00, 0x01, 0x00, 0x02];
    let undone = pdf_syntax::filter::apply_predictor(&data, 2, 2, 16, 2)
        .expect("TIFF Predictor 2 at sixteen bits over two colours");
    assert_eq!(&*undone, &[0x01, 0xFF, 0xFF, 0xFF, 0x02, 0x00, 0x00, 0x01]);
}

/// ISO 32000-2 §7.4.4.4: below a byte, each component wraps inside its own bits.
///
/// One colour at two bits, five columns, so the row is two bytes and the second holds one
/// component and six bits of padding. Each difference is 1 after a first component of 3, so the
/// sums are 3, 0, 1, 2, 3 modulo 4 — the wrap at the second component is the case a byte-wise sum
/// gets wrong, carrying into the neighbour on its left.
#[test]
fn the_tiff_predictor_wraps_a_sub_byte_component_in_its_own_bits() {
    // 3,1,1,1 | 1 then padding: 0b11_01_01_01, 0b01_000000.
    let data: Vec<u8> = vec![0b1101_0101, 0b0100_0000];
    let undone = pdf_syntax::filter::apply_predictor(&data, 2, 1, 2, 5)
        .expect("TIFF Predictor 2 at two bits");
    // 3,0,1,2 | 3: 0b11_00_01_10, 0b11_000000.
    assert_eq!(&*undone, &[0b1100_0110, 0b1100_0000]);
}

/// A depth Table 8 does not list is refused rather than passed through as though predicted.
///
/// Table 8 gives `/BitsPerComponent` "1, 2, 4, 8, and (PDF 1.5) 16", so a TIFF-predicted stream
/// stating 3 cannot be un-predicted, and the data handed back unchanged would be drawn as samples.
#[test]
fn the_tiff_predictor_refuses_a_depth_the_table_does_not_list() {
    assert!(pdf_syntax::filter::apply_predictor(&[0, 1, 2, 3], 2, 1, 3, 8).is_none());
}

/// A predictor code the clause does not define is refused rather than passed through.
///
/// Table 10 lists 1, 2 and 10 to 15 and nothing else. Passing unknown data through reads as
/// success, and for a cross-reference stream that is a table of invented offsets — so the
/// refusal is the safe answer and it is the one under test.
#[test]
fn a_predictor_the_clause_does_not_define_is_refused() {
    assert!(pdf_syntax::filter::apply_predictor(&[0, 1, 2, 3], 7, 1, 8, 3).is_none());
    assert!(
        pdf_syntax::filter::apply_predictor(&[0, 1, 2, 3], 2, 1, 8, 3).is_some(),
        "while a code the table does list decodes, so the refusal is about the code and \
         not about the data"
    );
    // Table 10's 1 is "no prediction", which `decode_with_parms` answers before reaching
    // here — so `apply_predictor` never sees it and says so by refusing that too.
    assert!(pdf_syntax::filter::apply_predictor(&[0, 1, 2, 3], 1, 1, 8, 3).is_none());
}

/// ISO 32000-2 §7.4.4.4: the fifth PNG filter type, Paeth, and each of its three answers.
///
/// The clause defers the algorithms to ISO/IEC 15948, where the Paeth predictor chooses
/// whichever of the left, upper and upper-left neighbours is nearest to `left + up - up_left`.
/// **Which of the three it returns is the whole of the filter**, so a case that happens to
/// pick the same byte every time would also pass against a decoder that implemented Up — the
/// row below is built so that the three positions answer *up*, *up-left* and *left* in turn,
/// and no simpler filter reproduces it.
///
/// It is here because the other four are covered by
/// `each_png_row_carries_its_own_filter_type`, which stops at Average.
#[test]
fn the_paeth_filter_chooses_between_its_three_neighbours() {
    let data: Vec<u8> = vec![
        0, 100, 95, 90, // None, so the row above is exactly these three bytes
        4, 5, 20, 10, // Paeth
    ];
    let undone = pdf_syntax::filter::apply_predictor(&data, 12, 1, 8, 3)
        .expect("a PNG predictor over three columns");
    // Position 0 has no left or upper-left, so the estimate is the upper byte and *up* wins:
    // 5 + 100 = 105. Position 1 estimates 105 + 95 - 100 = 100, which is upper-left exactly,
    // so *up-left* wins: 20 + 100 = 120. Position 2 estimates 120 + 90 - 95 = 115, nearest to
    // the left byte, so *left* wins: 10 + 120 = 130.
    assert_eq!(&*undone, &[100, 95, 90, 105, 120, 130]);
}

/// A trailing type byte with no row after it is accepted, and its type is never examined.
///
/// §7.4.4.4 puts one type byte in front of each row, so a stream whose last byte is a lone
/// tag is malformed — and this crate's rule for malformed input is to keep what decoded
/// rather than to discard it. The row contributes nothing because it has no bytes, which
/// means the tag never has to be one the clause defines: an undefined tag *with* a row is
/// refused by `a_predictor_the_clause_does_not_define_is_refused`'s sibling path, and an
/// undefined tag with no row is this.
///
/// Pinned because it is a behaviour that is easy to lose while tidying: it survives only as
/// long as the tag is examined where the bytes are (ADR 0667).
#[test]
fn a_trailing_type_byte_with_no_row_keeps_what_decoded() {
    // Three columns, so a row is a tag plus three bytes; the `9` is a fourth chunk of one.
    let undone = pdf_syntax::filter::apply_predictor(&[0, 1, 2, 3, 9], 12, 1, 8, 3)
        .expect("the whole rows still decode");
    assert_eq!(
        &*undone,
        &[1, 2, 3],
        "the complete row survives and the empty one adds nothing"
    );
}

/// ISO 32000-2 §7.4.1: every filter Table 6 names is supported, under both of its spellings.
///
/// **Errata Collection 3's Issue #216 is what makes this an obligation rather than an
/// observation.** The clause described a *file*, and Issue #216 (published on
/// pdf-issues.pdfa.org) strikes *files* from the sentence that opens §7.4.1's list of two
/// categories of filter, writing *processors shall* in its place, so the sentence becomes a
/// requirement on whatever reads the document.
/// The erratum's replacement is in italics rather than in a blockquote because an inserted word
/// is in no clause of `doc/md/`, which is what the conformance gate verifies a quotation
/// against.
///
/// Seventeen spellings rather than ten: §8.9.7's Table 92 abbreviates seven of Table 6's names
/// for an inline image, and `filter::decode_reported` admits both forms. What a name is entitled
/// to differ in is its *route* — five are byte-to-byte and decode here; `Crypt` is a
/// pass-through, because by the time a chain runs §7.6.2 has already decrypted the bytes; and
/// four produce image samples, which a function handing back a byte slice cannot describe, so
/// they are recognised for the image pipeline to run rather than decoded here.
///
/// **What it discriminates is a name falling off a match arm**, which nothing else in this
/// crate could see. Every filter in Table 6 has a test of its own *output* and not one of them
/// asks whether the table is covered, so a name dropped from `decode_reported` or from
/// `is_image_codec` becomes `FilterRefusal::Unsupported` — indistinguishable from a name no
/// table states — with every other test in the crate green.
#[test]
fn every_filter_table_6_names_is_supported_under_both_of_its_spellings() {
    use pdf_syntax::filter::{decode_reported, is_image_codec};
    use pdf_syntax::{FilterRefusal, Limits};

    // Table 6's ten, each with Table 92's abbreviation where it has one. `JBIG2Decode` and
    // `JPXDecode` have none because §8.9.7 forbids both in an inline image, and `Crypt` has
    // none because an inline image carries no `/Filter` a security handler could name.
    let table_6: [(&[u8], Option<&[u8]>); 10] = [
        (b"ASCIIHexDecode", Some(b"AHx")),
        (b"ASCII85Decode", Some(b"A85")),
        (b"LZWDecode", Some(b"LZW")),
        (b"FlateDecode", Some(b"Fl")),
        (b"RunLengthDecode", Some(b"RL")),
        (b"CCITTFaxDecode", Some(b"CCF")),
        (b"JBIG2Decode", None),
        (b"DCTDecode", Some(b"DCT")),
        (b"JPXDecode", None),
        (b"Crypt", None),
    ];

    // Four probes rather than one, so that the two spellings of a name are compared on data
    // each filter answers differently: nothing, a hexadecimal string, a base-85 group of four
    // zero bytes, and a run-length literal run followed by its end-of-data byte.
    let probes: [&[u8]; 4] = [b"", b"48656C6C6F>", b"z~>", b"\x04Hello\x80"];
    let answer =
        |filter: &[u8], probe: &[u8]| match decode_reported(filter, probe, None, Limits::DEFAULT) {
            Ok(decoded) => format!("{:?} {:?}", decoded.data, decoded.damage),
            Err(refusal) => format!("{refusal:?}"),
        };

    for (name, abbreviated) in table_6 {
        let spelling = String::from_utf8_lossy(name).into_owned();
        if is_image_codec(name) {
            assert_eq!(
                decode_reported(name, b"", None, Limits::DEFAULT).err(),
                Some(FilterRefusal::Unsupported),
                "{spelling} produces image samples, so this module must decline it and leave \
                 it to the image pipeline"
            );
        } else {
            for probe in probes {
                assert_ne!(
                    answer(name, probe),
                    format!("{:?}", FilterRefusal::Unsupported),
                    "{spelling} is one of Table 6's byte-to-byte filters and must be decoded here"
                );
            }
        }
        let Some(abbreviated) = abbreviated else {
            continue;
        };
        let short = String::from_utf8_lossy(abbreviated).into_owned();
        assert_eq!(
            is_image_codec(abbreviated),
            is_image_codec(name),
            "{short} is {spelling} written the way Table 92 abbreviates it, so it takes the \
             same route"
        );
        for probe in probes {
            assert_eq!(
                answer(abbreviated, probe),
                answer(name, probe),
                "{short} and {spelling} are one filter and must answer alike"
            );
        }
    }

    // The probes are not vacuous: at least one of them decodes, so a comparison of two
    // spellings is a comparison of two decodes rather than of two identical refusals.
    assert_eq!(
        &*decode_reported(b"AHx", b"48656C6C6F>", None, Limits::DEFAULT)
            .expect("Table 92's abbreviation of ASCIIHexDecode")
            .data,
        b"Hello",
        "Table 92's `AHx` decodes what `ASCIIHexDecode` decodes"
    );
    assert_eq!(
        &*decode_reported(b"Crypt", b"Hello", None, Limits::DEFAULT)
            .expect("Crypt is a pass-through here")
            .data,
        b"Hello",
        "§7.4.10's filter passes the bytes through: §7.6.2 decrypted them before the chain ran"
    );
}

/// Deflates with the same library the decoder uses, which is what a producer would have done.
fn deflate(data: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).expect("writing to a Vec");
    encoder.finish().expect("finishing into a Vec")
}

/// ASCII85-encodes, including §7.4.3's `~>` terminator.
///
/// Written here rather than pulled in, because the decoder under test is the only other
/// implementation in the tree and a shared one would compare it with itself.
fn ascii85(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for group in data.chunks(4) {
        let mut word = 0u32;
        for index in 0..=3 {
            word = word.wrapping_shl(8) | u32::from(group.get(index).copied().unwrap_or(0));
        }
        if word == 0 && group.len() == 4 {
            out.push(b'z');
            continue;
        }
        let mut digits = [0u8; 5];
        let mut value = word;
        for digit in digits.iter_mut().rev() {
            *digit = b'!'.saturating_add(u8::try_from(value % 85).expect("a remainder below 85"));
            value /= 85;
        }
        // A partial final group writes one more character than it has bytes.
        out.extend_from_slice(digits.get(..group.len() + 1).unwrap_or(&digits));
    }
    out.extend_from_slice(b"~>");
    out
}

/// §7.4.4.4 and PNG §9.2 filter bytes independently even for sixteen-bit RGB samples.
#[test]
fn png_sub_uses_the_same_byte_of_the_previous_rgb16_pixel() {
    // First pixel RGB16 = 00ff,0102,ff00; second = 0101,0204,0100.
    // Sub's six-byte stride and byte-wise modulo sums differ from TIFF's component sums:
    // the red low byte is ff+02 -> 01 without a carry into red's high byte.
    let data = [
        1, 0x00, 0xff, 0x01, 0x02, 0xff, 0x00, 0x01, 0x02, 0x01, 0x02, 0x02, 0x00,
    ];
    let undone = pdf_syntax::filter::apply_predictor(&data, 11, 3, 16, 2)
        .expect("PNG Sub at sixteen bits and three colors");
    assert_eq!(
        &*undone,
        &[
            0x00, 0xff, 0x01, 0x02, 0xff, 0x00, 0x01, 0x01, 0x02, 0x04, 0x01, 0x00
        ]
    );
}

/// §7.4.4.4 and PNG §9.2 predict packed bytes, with left neighbors reset at each row.
#[test]
fn png_sub_predicts_packed_bytes_and_restarts_after_row_padding() {
    // Five two-bit samples occupy two bytes per row. First row: 0,1,2,3,3;
    // second: 3,2,1,0,1. Low six bits of each final byte are row padding.
    // Source bytes: 1b c0 / e4 40. Sub deltas: 1b a5 / e4 5c (modulo256).
    let data = [1, 0x1b, 0xa5, 1, 0xe4, 0x5c];
    let undone = pdf_syntax::filter::apply_predictor(&data, 11, 1, 2, 5)
        .expect("packed PNG Sub with independently padded rows");
    assert_eq!(&*undone, &[0x1b, 0xc0, 0xe4, 0x40]);
}

/// `/DL` is not the framing even where the bytes at its offset look like the stream's end.
///
/// Table 5: `/Length` is "\[t]he number of bytes from the beginning of the line following the
/// keyword stream to the last byte just before the keyword endstream", and `/DL` is "the number
/// of bytes in the decoded (defiltered) stream", a hint. A reader that framed by `/DL` and checked
/// for `endstream` there would be satisfied by a payload that carries the keyword's bytes at that
/// offset, and would cut the stream short. `RunLengthDecode` (§7.4.5) makes the payload exact:
/// nine one-byte literal runs `00 61`, then one ten-byte run `09` holding a line feed and
/// `endstream`, then EOD `80` — 30 encoded bytes, 19 decoded, and the encoded bytes from offset 19
/// on begin with that line feed.
#[test]
fn dl_at_an_offset_where_endstream_appears_still_does_not_frame_the_stream() {
    let mut encoded = Vec::new();
    for _ in 0..9 {
        encoded.extend_from_slice(&[0x00, b'a']);
    }
    encoded.push(0x09);
    encoded.extend_from_slice(b"\nendstream");
    encoded.push(0x80);
    assert_eq!(encoded.len(), 30);
    assert_eq!(
        &encoded[19..29],
        b"\nendstream",
        "the keyword's bytes at /DL's offset"
    );

    let expected = b"aaaaaaaaa\nendstream";
    let entries = format!("/Filter /RunLengthDecode /DL {}", expected.len());
    let document = document_with_stream(&entries, &encoded);
    assert!(!document.was_recovered(), "the fixture has an exact xref");
    assert_eq!(
        decoded(&document),
        expected.as_slice(),
        "/Length frames the 30 encoded bytes; /DL's 19 is the decoded count"
    );
}

#[test]
fn dl_is_a_decoded_length_hint_and_does_not_replace_encoded_length() {
    // This valid Flate stream has a correct /DL for its decoded bytes and a distinct
    // encoded /Length. The expected payload is literal, independent of the decoder.
    let expected = b"decoded stream bytes have their own length";
    let encoded = deflate(expected);
    assert_ne!(
        encoded.len(),
        expected.len(),
        "fixture distinguishes both lengths"
    );

    let control = document_with_stream("/Filter /FlateDecode", &encoded);
    assert!(!control.was_recovered(), "direct control has exact xref");
    assert!(
        !control.cross_reference_chain_was_cut(),
        "direct control has no cut xref chain"
    );
    assert_eq!(decoded(&control), expected.as_slice());

    let entries = format!("/Filter /FlateDecode /DL {}", expected.len());
    let hinted = document_with_stream(&entries, &encoded);
    assert!(!hinted.was_recovered(), "hinted fixture has exact xref");
    assert!(
        !hinted.cross_reference_chain_was_cut(),
        "hinted fixture has no cut xref chain"
    );
    assert_eq!(
        decoded(&hinted),
        expected.as_slice(),
        "/DL describes the decoded byte count; /Length still frames the encoded bytes"
    );
}

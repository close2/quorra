//! Every standard filter `pdf-syntax` decodes answers to [`Limits::max_stream_len`] itself, so a
//! `/Filter` chain's one budget ([`ChainBudget`], ISO 32000-2 §7.3.8.2 Table 5) refuses the
//! stage that passes it, whichever filter that stage is (ADR 7165, after ADR 7134).
//!
//! > Multiple filters shall be specified in the order in which they are to be applied.
//!
//! **Each overrun sits on the filter under test**: the stage in front of it is a `/Crypt` stage
//! (§7.4.10, "the first filter in the Filter array entry"), which passes the raw bytes through and
//! so spends exactly their length, leaving the filter under test less than its own output. Every
//! stage alone fits the bound, so a reader that bounded each stage by itself, or a filter that
//! checked nothing, would decode the chain whole. Each fixture has a control whose bound is the
//! two stages' sum, which decodes. The `/Crypt` stage's own bound has its own test, and the last
//! test runs `ASCIIHexDecode` behind a `FlateDecode` stage from a document.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot be built must fail loudly, and the LZW packer's \
              arithmetic is over a few dozen nine-bit codes"
)]

use pdf_syntax::filter::{ChainBudget, FilterRefusal};
use pdf_syntax::serialize::flate_encode;
use pdf_syntax::{Document, Limits, ObjectId, StreamRefusal};

/// The default bounds with `max_stream_len` moved.
fn bounded(max_stream_len: usize) -> Limits {
    Limits {
        max_stream_len,
        ..Limits::DEFAULT
    }
}

/// Runs `[/Crypt filter]` over `encoded` under one budget of `bound`, answering the decoded bytes.
fn behind_crypt(filter: &[u8], encoded: &[u8], bound: usize) -> Result<Vec<u8>, FilterRefusal> {
    let mut budget = ChainBudget::new(bounded(bound));
    let passed = budget.decode_stage(b"Crypt", encoded, None)?;
    let decoded = budget.decode_stage(filter, &passed.data, None)?;
    Ok(decoded.data.to_vec())
}

/// Asserts both halves for one filter: under a bound below `encoded`'s length plus `expected`'s,
/// the stage of `filter` is refused naming the chain's bound; at their sum, it decodes `expected`.
fn holds_the_bound(filter: &[u8], encoded: &[u8], expected: &[u8]) {
    let sum = encoded.len().saturating_add(expected.len());
    let tight = sum.saturating_sub(1);
    assert!(
        encoded.len() <= tight && expected.len() <= tight,
        "the fixture has each stage fit the tight bound alone"
    );
    assert_eq!(
        behind_crypt(filter, encoded, tight),
        Err(FilterRefusal::TooLarge { limit: tight }),
        "{} decoded past what the chain's earlier stage left it",
        String::from_utf8_lossy(filter)
    );
    assert_eq!(
        behind_crypt(filter, encoded, sum).as_deref(),
        Ok(expected),
        "{} decodes under a bound that holds both stages",
        String::from_utf8_lossy(filter)
    );
}

/// Packs LZW codes high-order bit first, §7.4.4.2's order, all at `width` bits.
fn pack_codes(codes: &[u16], width: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut held: u32 = 0;
    let mut bits: u32 = 0;
    for &code in codes {
        held = (held << width) | (u32::from(code) & ((1u32 << width) - 1));
        bits += width;
        while bits >= 8 {
            out.push(u8::try_from((held >> (bits - 8)) & 0xFF).expect("masked to a byte"));
            bits -= 8;
        }
    }
    if bits > 0 {
        out.push(u8::try_from((held << (8 - bits)) & 0xFF).expect("masked to a byte"));
    }
    out
}

/// §7.4.2: one byte for every two hexadecimal digits, so this filter cannot inflate; behind a
/// stage that spent most of the budget, its output still passes what is left. With the stage
/// checking no bound, the chain decoded whole under the tight bound.
#[test]
fn ascii_hex_decode_holds_the_bound_behind_an_earlier_stage() {
    let payload = [b'A'; 64];
    let mut encoded = b"41".repeat(64);
    encoded.push(b'>');
    holds_the_bound(b"ASCIIHexDecode", &encoded, &payload);
}

/// §7.4.3: `z` is four zero bytes.
#[test]
fn ascii85_decode_holds_the_bound_behind_an_earlier_stage() {
    let mut encoded = b"z".repeat(16);
    encoded.extend_from_slice(b"~>");
    holds_the_bound(b"ASCII85Decode", &encoded, &[0u8; 64]);
}

/// §7.4.4.2: forty literal codes and the EOD marker (257), all nine bits wide.
#[test]
fn lzw_decode_holds_the_bound_behind_an_earlier_stage() {
    let mut codes: Vec<u16> = (0..40u16).map(|index| 65 + index % 26).collect();
    let expected: Vec<u8> = codes
        .iter()
        .map(|&code| u8::try_from(code).expect("a literal code is a byte"))
        .collect();
    codes.push(257);
    holds_the_bound(b"LZWDecode", &pack_codes(&codes, 9), &expected);
}

/// §7.4.4.1's zlib stream of sixty-four zeros.
#[test]
fn flate_decode_holds_the_bound_behind_an_earlier_stage() {
    let expected = [0u8; 64];
    let encoded = flate_encode(&expected, 9).expect("a zlib stream of zeros");
    holds_the_bound(b"FlateDecode", &encoded, &expected);
}

/// §7.4.5: a length byte of 254 repeats the next byte three times, and 128 is EOD.
#[test]
fn run_length_decode_holds_the_bound_behind_an_earlier_stage() {
    let mut encoded = [254, b'x'].repeat(20);
    encoded.push(128);
    holds_the_bound(b"RunLengthDecode", &encoded, &[b'x'; 60]);
}

/// §7.4.10: the `/Crypt` stage's output is its input, and a chain run under less than that input
/// is refused at that stage rather than handed the bytes. With the stage passing its input through
/// unchecked, this chain decoded the hundred bytes under a bound of sixty-four.
#[test]
fn crypt_holds_the_bound_it_is_given() {
    let raw = [b'x'; 100];
    let mut budget = ChainBudget::new(bounded(64));
    assert_eq!(
        budget.decode_stage(b"Crypt", &raw, None).err(),
        Some(FilterRefusal::TooLarge { limit: 64 }),
        "the stage handed back more than the chain's bound"
    );
    let mut budget = ChainBudget::new(bounded(100));
    assert_eq!(
        budget
            .decode_stage(b"Crypt", &raw, None)
            .map(|passed| passed.data.len()),
        Ok(100),
        "the control: the same bytes under a bound that holds them"
    );
}

/// A file whose object 4 is `stream` under `dict`, with a classic table over its four objects.
fn file_with_stream(dict: &str, stream: &[u8]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for chunk in [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
        "2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n",
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n",
    ] {
        offsets.push(out.len());
        out.extend_from_slice(chunk.as_bytes());
    }
    offsets.push(out.len());
    out.extend_from_slice(
        format!("4 0 obj\n<< {dict} /Length {} >>\nstream\n", stream.len()).as_bytes(),
    );
    out.extend_from_slice(stream);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    let table = out.len();
    out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n").as_bytes(),
    );
    out
}

/// The decoded length, or the refusal, of object 4 — `[/FlateDecode /ASCIIHexDecode]` over 4 096
/// bytes — opened under `max_stream_len`.
fn hex_behind_flate_under(max_stream_len: usize) -> Result<usize, StreamRefusal> {
    let mut hex = b"00".repeat(4096);
    hex.push(b'>');
    let encoded = flate_encode(&hex, 9).expect("a zlib stream of hexadecimal digits");
    let bytes = file_with_stream("/Filter [/FlateDecode /ASCIIHexDecode]", &encoded);
    let document = Document::open_with_limits(bytes, bounded(max_stream_len))
        .expect("the file is well formed");
    let object = document.get(ObjectId::new(4, 0));
    let stream = object.as_stream().expect("object 4 is the stream");
    document
        .decoded_stream_data_reported(stream)
        .map(|decoded| decoded.data.len())
}

/// **From a document: the `FlateDecode` stage emits 8 193 bytes and the `ASCIIHexDecode` stage
/// 4 096, and a bound of 10 000 holds either alone and not both**, so the refusal names the
/// hexadecimal stage and the document's bound. The control's bound is the sum.
#[test]
fn a_document_chain_is_refused_on_its_hexadecimal_stage() {
    assert_eq!(
        hex_behind_flate_under(10_000),
        Err(StreamRefusal::Filter {
            name: "ASCIIHexDecode".to_owned(),
            why: FilterRefusal::TooLarge { limit: 10_000 },
        }),
        "the chain decoded past one budget on its last stage"
    );
    assert_eq!(hex_behind_flate_under(8193 + 4096), Ok(4096));
}

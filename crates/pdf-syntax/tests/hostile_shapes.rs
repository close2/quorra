//! What a hostile file's shape can make this crate do, each case run alone in a child process
//! under a stack, a processor-time and a memory bound (review 2498's harness C8, ADR 4325).
//!
//! The findings are review 2490's: N01, a chain of loads deeper than the stack, and N11, a
//! cross-reference stream whose `/W` sum overflows. Each was a crash from a file of kilobytes —
//! an abort or a panic where `CLAUDE.md` principle 1 asks for a typed answer — and each test here
//! runs the finding's own input, failing on the tree before its fix.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not open is a test fault, and saying so loudly is the \
              only answer"
)]

#[path = "../../../tools/conformance/test-support/counting_allocator.rs"]
mod counting_allocator;
#[path = "../../../tools/conformance/test-support/hostile_shapes.rs"]
mod hostile_shapes;

use std::fmt::Write as _;
use std::time::Duration;

use hostile_shapes::Bounds;
use pdf_syntax::{Document, Object, ObjectId};

/// Ten seconds of processor time and a gibibyte, counted: far above what either case needs once
/// it is bounded, and far below what an unbounded one takes.
fn bounds() -> Bounds {
    Bounds::new(Duration::from_secs(10), 1 << 30).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    )
}

/// 2490-N01: twenty thousand streams, each `/Length` naming the next, loaded from the first on a
/// thread of one mebibyte.
///
/// ISO 32000-2 §7.3.8.2 lets `/Length` be "an indirect reference", so loading a stream may load
/// another object, and nothing in a file stops that other from being a stream with an indirect
/// `/Length` of its own. No stream is a length, whatever its own is, so the reader stops at the
/// second: the first is cut at its `endstream`, the repair recorded, and the second is read the same
/// when it is asked for itself (ADR 10090).
#[test]
fn a_chain_of_indirect_lengths_ends_in_a_repair_not_an_overflow() {
    const STREAMS: u32 = 20_000;
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
    ];
    objects.extend(hostile_shapes::chain(3, STREAMS, |_, next| match next {
        Some(next) => format!("<< /Length {next} 0 R >>\nstream\nab\nendstream").into_bytes(),
        None => b"2".to_vec(),
    }));
    let bytes = hostile_shapes::file(&objects, 1, "");

    let outcome = hostile_shapes::in_a_child(bounds().with_stack(1 << 20), move || {
        let document = Document::open(bytes).expect("the table is exact, so the file opens");
        let first = document.get(ObjectId::new(3, 0));
        assert!(
            matches!(first, Object::Stream(_)),
            "the first stream is still read, its length found by its `endstream`"
        );
        assert!(
            document
                .repair_classes()
                .iter()
                .any(|class| class.name == "syntax/stream-extent-from-endstream"),
            "a length that is no integer is recorded by name"
        );
        assert!(
            document.cuts().is_empty(),
            "nothing was given up: {:?}",
            document.cuts()
        );
    });
    outcome.assert_within_bounds();
}

/// A file whose only cross-reference section is a stream stating `fields` beside `/Type /XRef
/// /Size 4 /Root 1 0 R`, over eight bytes of data.
fn under_a_stream_section(fields: &str) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    bytes.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    bytes.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n");
    let xref_at = bytes.len();
    bytes.extend_from_slice(
        format!("3 0 obj\n<< /Type /XRef /Size 4 /Root 1 0 R {fields} /Length 8 >>\nstream\n")
            .as_bytes(),
    );
    bytes.extend_from_slice(b"\x01\x00\x09\x00\x01\x00\x3a\x00\nendstream\nendobj\n");
    bytes.extend_from_slice(format!("startxref\n{xref_at}\n%%EOF\n").as_bytes());
    bytes
}

/// Opens `bytes` in a child and asserts that the catalog is found and a repair recorded.
fn opens_by_its_headers(bytes: Vec<u8>) {
    let outcome = hostile_shapes::in_a_child(bounds(), move || {
        let document = Document::open(bytes).expect("a refused section leaves a scan");
        assert!(
            document.catalog().is_ok(),
            "the catalog is found by its header"
        );
        assert!(
            !document.repairs().is_empty(),
            "reading the file by its headers is a repair, recorded"
        );
    });
    outcome.assert_within_bounds();
}

/// 2490-N11: a cross-reference stream whose `/W` widths sum past the largest integer.
///
/// ISO 32000-2 §7.5.8.2 Table 17 makes the sum of `/W` "the total length of each entry", and a
/// sum no integer can hold describes no entry, so the section is refused and the file is read the
/// way a damaged table is: its objects are found by their headers.
#[test]
fn a_w_sum_past_the_largest_integer_refuses_the_section_without_a_panic() {
    opens_by_its_headers(under_a_stream_section(
        "/W [9223372036854775807 9223372036854775807 2]",
    ));
}

/// N11's shape one sum later: Table 17's `/Index` pairs, whose counts the reader totals to ask how
/// many records the data should carry. Three counts of the largest integer pass what the total
/// can hold, and the total is a bound on what is read, so it saturates rather than panicking.
#[test]
fn an_index_total_past_the_largest_integer_does_not_panic() {
    opens_by_its_headers(under_a_stream_section(
        "/W [1 2 1] /Index [0 9223372036854775807 0 9223372036854775807 \
         0 9223372036854775807]",
    ));
}

/// What one value of `2^16` entries, named `2^16` times and every answer kept, may hold at once:
/// the value once and a handle per answer, a few mebibytes; a copy per answer is `2^32` entries.
const ONE_VALUE_AND_ITS_HANDLES: usize = 64 << 20;

/// How many entries the shared value has, and how many times it is fetched.
const SHARED: usize = 1 << 16;

/// Fetches object 3 of `bytes` [`SHARED`] times and keeps every answer, in a child bounded by
/// [`ONE_VALUE_AND_ITS_HANDLES`], and checks each answer is a `kind` of [`SHARED`] entries.
fn every_answer_kept(bytes: Vec<u8>, kind: &'static str) {
    let bounds = Bounds::new(Duration::from_secs(10), ONE_VALUE_AND_ITS_HANDLES).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, move || {
        let document = Document::open(bytes).expect("the table is exact, so the file opens");
        let answers: Vec<Object> = (0..SHARED)
            .map(|_| document.get(ObjectId::new(3, 0)))
            .collect();
        for answer in &answers {
            let entries = match answer {
                Object::Dictionary(dictionary) => dictionary.len(),
                Object::Array(items) => items.len(),
                _ => 0,
            };
            assert_eq!((answer.type_name(), entries), (kind, SHARED));
        }
    });
    println!("{kind}: peak {:?} bytes", outcome.peak);
    outcome.assert_within_bounds();
}

/// Review 2498's R04 and its construction C1: one indirect dictionary of `2^16` entries, fetched
/// `2^16` times and every answer kept.
///
/// ISO 32000-2 §7.3.10: "Any object in a PDF file may be labelled as an indirect object", which
/// "gives the object a unique object identifier by which other objects can refer to it" — one
/// object, named by as many references as the file writes. `Document::get` answers from its cache,
/// so an answer that copied the dictionary made k references hold k copies; an answer that
/// shares it holds one dictionary and k handles (ADR 4413).
#[test]
fn a_dictionary_named_many_times_is_held_once() {
    let entries: String = (0..SHARED).fold(String::new(), |mut entries, key| {
        let _ = write!(entries, "/K{key} {key} ");
        entries
    });
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
        format!("<< {entries}>>").into_bytes(),
    ];
    every_answer_kept(hostile_shapes::file(&objects, 1, ""), "dictionary");
}

/// R04 and C1 for the other container: one indirect array of `2^16` integers, fetched `2^16`
/// times and every answer kept, under the same §7.3.10 reading (ADR 4414).
#[test]
fn an_array_named_many_times_is_held_once() {
    let items: String = (0..SHARED).fold(String::new(), |mut items, item| {
        let _ = write!(items, "{item} ");
        items
    });
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
        format!("[ {items}]").into_bytes(),
    ];
    every_answer_kept(hostile_shapes::file(&objects, 1, ""), "array");
}

/// 2490-N09: Table 23's `/Recipients`, 2^16 references to one string of a mebibyte.
///
/// The public-key handler reads the recipient lists before it asks for a certificate, and it read
/// each entry as a copy of the string's bytes: 64 GiB from a file of under two mebibytes. Each
/// entry is the one string's shared bytes now (ADR 4415). Whether the file then opens — no
/// certificate is offered — is not what is asked; what it holds while answering is.
#[test]
fn a_recipient_string_named_many_times_is_held_once() {
    let recipients = (0..SHARED).map(|_| "3 0 R").collect::<Vec<_>>().join(" ");
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
        format!("({})", "a".repeat(1 << 20)).into_bytes(),
        format!(
            "<< /Filter /Adobe.PubSec /SubFilter /adbe.pkcs7.s4 /V 2 /Length 128 \
             /Recipients [{recipients}] >>"
        )
        .into_bytes(),
    ];
    let bytes = hostile_shapes::file(&objects, 1, "/Encrypt 4 0 R /ID [<00> <00>]");
    let outcome = hostile_shapes::in_a_child(bounds_of(ONE_VALUE_AND_ITS_HANDLES), move || {
        let _ = Document::open(bytes);
    });
    println!("recipients: peak {:?} bytes", outcome.peak);
    outcome.assert_within_bounds();
}

/// Ten seconds of processor time and `memory` bytes live at once, counted.
fn bounds_of(memory: usize) -> Bounds {
    Bounds::new(Duration::from_secs(10), memory).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    )
}

/// How many times a 2490-N02 shape is repeated: the finding's own count.
const HEADERS: usize = 1 << 16;

/// Scans `bytes` for its object headers in a child under [`bounds`], and returns how many
/// objects the table holds.
fn scanned_in_a_child(bytes: Vec<u8>, expect: impl Fn(&pdf_syntax::XrefTable) + Send + 'static) {
    let outcome = hostile_shapes::in_a_child(bounds(), move || {
        let table = pdf_syntax::xref::scan_for_objects(&bytes, pdf_syntax::Limits::default());
        expect(&table);
    });
    outcome.assert_within_bounds();
}

/// 2490-N02: `1 0 obj<<>>stream` and a line end, 2^16 times, with no `endstream` anywhere.
///
/// ISO 32000-2 Annex C.4 lets a reader rebuild a damaged table "by scanning all the objects in the
/// file", and each candidate here is a stream whose data runs to the file's end. Searched for from
/// each candidate, that end is a pass over the rest of the file per candidate — about forty
/// gigabytes over this file of 1.2 MB, far past ten seconds — where one index of the file's
/// `endstream` keywords answers each in a lookup (ADR 5605).
#[test]
fn streams_with_no_endstream_are_scanned_in_one_pass() {
    let bytes = b"1 0 obj<<>>stream\n".repeat(HEADERS);
    scanned_in_a_child(bytes, |table| {
        assert_eq!(table.len(), 1, "every candidate is object 1");
    });
}

/// 2490-N02's second shape: `1 0 obj (` 2^16 times, each string open to the end of the file.
///
/// §7.3.4.2 ends a literal string at its balancing `)`, and none comes, so each candidate's
/// string runs over every candidate after it, and is read to the input's end as a repair. Each is
/// read up to the next header instead, and past it only from an allowance of one file length
/// (ADR 5605), so the scan reads the file a bounded number of times rather than once per candidate.
#[test]
fn strings_open_to_the_end_are_scanned_in_one_pass() {
    let bytes = b"1 0 obj (".repeat(HEADERS);
    scanned_in_a_child(bytes, |table| {
        assert_eq!(table.len(), 1, "every candidate is object 1");
    });
}

/// N02's shape after the data: 2^16 streams whose data all ends at one `endstream`, followed by a
/// string open for a mebibyte. A candidate that read on past its data for `endstream` and `endobj`
/// would read that string once per candidate; past its data a candidate reads only its own stretch.
#[test]
fn streams_ending_at_one_keyword_do_not_each_read_past_it() {
    let mut bytes = b"1 0 obj<<>>stream\n".repeat(HEADERS);
    bytes.extend_from_slice(b"\nendstream (");
    bytes.extend(std::iter::repeat_n(b'x', 1 << 20));
    scanned_in_a_child(bytes, |table| {
        assert_eq!(
            table.len(),
            1,
            "the first stream's data holds every other candidate"
        );
    });
}

/// N02's third site, `Document::damaged_dictionaries`: `4 0 obj << /A (` 2^16 times, each
/// dictionary's first value a string open to the end of the file, read per header.
///
/// They stand behind a whole object 3 of a file whose table is exact, so that the file opens by its
/// table, nothing rebuilds it, and the scan the test is for is the only one the headers meet.
#[test]
fn damaged_dictionaries_open_to_the_end_are_read_in_one_pass() {
    let mut third = b"0\nendobj\n".to_vec();
    third.extend(b"4 0 obj << /A (".repeat(HEADERS));
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
        third,
    ];
    let bytes = hostile_shapes::file(&objects, 1, "");
    let outcome = hostile_shapes::in_a_child(bounds(), move || {
        let document = Document::open(bytes).expect("the table is exact, so the file opens");
        let damaged = document.damaged_dictionaries();
        assert_eq!(
            damaged.keys().copied().collect::<Vec<_>>(),
            [4],
            "the unclosed dictionaries all bear one number, and the scan came to them"
        );
    });
    outcome.assert_within_bounds();
}

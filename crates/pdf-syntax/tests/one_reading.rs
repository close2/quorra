//! An object reads one way, whichever object of the file was asked for before it.
//!
//! ISO 32000-2 §7.3.10 gives an indirect object one value. What it takes to read a compressed
//! object is its object stream (§7.5.7), and nothing keeps that stream's dictionary from naming a
//! member of the stream, or of another that needs this one. Each file here is read once for every
//! order its objects can be asked in, by a document that has read nothing before.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that does not open, and a sum of its few lengths that overflows, \
              are test faults, and saying so loudly is the only answer"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_syntax::{Document, Limits, Object, ObjectId, repair};

/// The parameters of a PNG predictor over rows of 80 bytes (Table 8), with a space before them so
/// that they are read alike from either of two neighbouring offsets.
const PARAMETERS: &str = " << /Predictor 12 /Columns 80 >>";

/// `data` as a zlib stream of one stored block (RFC 1950, RFC 1951 section 3.2.4), in hexadecimal.
fn stored(data: &[u8]) -> String {
    let (mut low, mut high) = (1_u32, 0_u32);
    for byte in data {
        low = (low + u32::from(*byte)) % 65_521;
        high = (high + low) % 65_521;
    }
    let length = u16::try_from(data.len()).expect("one stored block");
    let mut bytes = vec![0x78, 0x01, 0x01];
    bytes.extend(length.to_le_bytes());
    bytes.extend((!length).to_le_bytes());
    bytes.extend(data);
    bytes.extend(((high << 16) | low).to_be_bytes());
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// An object stream that reads two ways by whether its `/DecodeParms`, object `needs`, is read:
/// it holds object `gives`, [`PARAMETERS`], and object `shows`, which is `6 0 R` where the
/// predictor takes its tag byte off the row and `16 0 R` where nothing does.
fn two_ways(gives: u32, shows: u32, needs: u32) -> String {
    let second = PARAMETERS.len() + 2;
    let heads = format!("{gives} 0 {shows} {second} ");
    let row = format!("{heads}{PARAMETERS} 16 0 R ");
    let data = stored(format!("\0{row:<80}").as_bytes());
    format!(
        "<< /Type /ObjStm /N 2 /First {} /Filter [/ASCIIHexDecode /FlateDecode] \
         /DecodeParms [null {needs} 0 R] /Length {} >>\nstream\n{data}>\nendstream",
        heads.len(),
        data.len() + 1,
    )
}

/// An object stream holding `members`, with `entries` beside what Table 16 requires.
fn plain(members: &[(u32, &str)], entries: &str) -> String {
    let (mut heads, mut bodies) = (String::new(), String::new());
    for (number, body) in members {
        let _ = write!(heads, "{number} {} ", bodies.len());
        let _ = write!(bodies, "{body} ");
    }
    format!(
        "<< /Type /ObjStm /N {} /First {} /Length {} {entries} >>\nstream\n{heads}{bodies}\n\
         endstream",
        members.len(),
        heads.len(),
        heads.len() + bodies.len(),
    )
}

/// A file of `objects` and a catalog, the members each `(object stream, member)` of `compressed`
/// names filed in that stream, all under a cross-reference stream.
fn file(objects: &[(u32, String)], compressed: &[(u32, u32)]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut entries = BTreeMap::new();
    let catalog = (1, "<< /Type /Catalog >>".to_owned());
    for (number, body) in std::iter::once(&catalog).chain(objects) {
        entries.insert(*number, format!("01{:08x}00", out.len()));
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let mut held = BTreeMap::new();
    for (stream, member) in compressed {
        let at = held.entry(stream).or_insert(0_u8);
        entries.insert(*member, format!("02{stream:08x}{at:02x}"));
        *at += 1;
    }
    let (mut index, mut data) = (String::new(), String::new());
    for (number, entry) in &entries {
        let _ = write!(index, "{number} 1 ");
        data.push_str(entry);
    }
    let table = out.len();
    let _ = write!(
        out,
        "999 0 obj\n<< /Type /XRef /Size 1000 /Root 1 0 R /W [1 4 1] /Index [{index}] \
         /Filter /ASCIIHexDecode /Length {} >>\nstream\n{data}>\nendstream\nendobj\n\
         startxref\n{table}\n%%EOF\n",
        data.len() + 1,
    );
    out.into_bytes()
}

/// Object `number` of `document`.
fn read(document: &Document, number: u32) -> Object {
    document.get(ObjectId::new(number, 0))
}

/// Asserts that each of `numbers` reads as it does alone, whichever one or two of them were read
/// before it, and returns what each reads as.
fn read_one_way(bytes: &[u8], numbers: &[u32]) -> Vec<Object> {
    read_one_way_within(bytes, numbers, Limits::default())
}

/// [`read_one_way`] under `limits`.
fn read_one_way_within(bytes: &[u8], numbers: &[u32], limits: Limits) -> Vec<Object> {
    let open = || {
        Document::open_with_limits(bytes.to_vec(), limits)
            .expect("the table is exact, so the file opens")
    };
    let alone: Vec<Object> = numbers
        .iter()
        .map(|&number| read(&open(), number))
        .collect();
    for &first in numbers {
        for &second in numbers {
            let document = open();
            let _ = (read(&document, first), read(&document, second));
            for (&number, alone) in numbers.iter().zip(&alone) {
                assert_eq!(
                    &read(&document, number),
                    alone,
                    "{number} after {first} and {second}"
                );
            }
        }
    }
    alone
}

/// The reference to object `number`.
fn to(number: u32) -> Object {
    Object::Reference(ObjectId::new(number, 0))
}

/// **An object stream that holds its own parameters**: they are reached through themselves, which
/// is no value (§7.3.10), whether they are asked for or their neighbour is.
#[test]
fn a_stream_that_holds_its_own_parameters_reads_one_way() {
    let bytes = file(&[(50, two_ways(30, 31, 30))], &[(50, 30), (50, 31)]);
    assert_eq!(read_one_way(&bytes, &[30, 31])[1], to(16));
}

/// The same through a second stream, each holding the other's, and through a third that needs one
/// of the two and is needed by neither.
#[test]
fn streams_that_hold_each_others_parameters_read_one_way() {
    let bytes = file(
        &[
            (50, two_ways(30, 31, 40)),
            (51, two_ways(40, 41, 30)),
            (52, two_ways(45, 46, 41)),
            (53, two_ways(47, 48, 40)),
        ],
        &[
            (50, 30),
            (50, 31),
            (51, 40),
            (51, 41),
            (52, 45),
            (52, 46),
            (53, 47),
            (53, 48),
        ],
    );
    let read = read_one_way(&bytes, &[30, 31, 40, 41, 45, 46, 47, 48]);
    assert_eq!([&read[1], &read[3]], [&to(16), &to(16)]);
}

/// **What a stream needs and another holds is read there**: nothing leads back, so the parameters
/// are the ones the file states, for each entry of the dictionary and through a stream between.
#[test]
fn a_stream_whose_parameters_another_holds_reads_with_them() {
    let counted = plain(&[(60, "(a)"), (61, "(b)")], "")
        .replace("/N 2", "/N 70 0 R")
        .replace("/First 10", "/First 71 0 R");
    assert!(counted.contains("/First 71 0 R"));
    let bytes = file(
        &[
            (50, two_ways(30, 31, 40)),
            (51, two_ways(40, 41, 42)),
            (42, PARAMETERS.to_owned()),
            (52, counted),
            (53, plain(&[(70, "2"), (71, "10")], "/Extends 52 0 R")),
        ],
        &[
            (50, 30),
            (50, 31),
            (51, 40),
            (51, 41),
            (52, 60),
            (52, 61),
            (53, 70),
            (53, 71),
        ],
    );
    let read = read_one_way(&bytes, &[31, 41, 60, 61, 30, 40, 70, 71]);
    assert_eq!([&read[0], &read[1]], [&to(6), &to(6)]);
    assert_eq!(read[2], Object::String(b"a"[..].into()));
    assert_eq!(read[3], Object::String(b"b"[..].into()));
    let document = Document::open(bytes).expect("a valid file");
    let _ = [31, 41, 60].map(|number| read_and_drop(&document, number));
    // The members that are references are there to be told apart (§7.5.7 has a member be a value).
    let classes: Vec<_> = document.repair_classes();
    assert_eq!(classes, [&repair::OBJECT_STREAM_MEMBER_A_REFERENCE]);
    assert!(!document.has_circular_object_streams());
}

/// Every order of `numbers`.
fn orders(numbers: &[u32]) -> Vec<Vec<u32>> {
    let Some((&first, rest)) = numbers.split_first() else {
        return vec![Vec::new()];
    };
    orders(rest)
        .into_iter()
        .flat_map(|order| {
            (0..=order.len()).map(move |at| {
                let mut order = order.clone();
                order.insert(at, first);
                order
            })
        })
        .collect()
}

/// **Every way three object streams can take their parameters from one another**, or from an object
/// outside them all, read in every order of what they hold (ADR 10271). A stream reads with its
/// parameters unless it needs itself, or one that does.
#[test]
fn three_streams_read_one_way_in_every_order() {
    const OUTSIDE: u32 = 40;
    let held = [30, 60, 31, 61, 32, 62];
    let orders = orders(&held);
    assert_eq!(orders.len(), 720);
    let sources = [30, 31, 32, OUTSIDE];
    for named in (0..64_usize).map(|at| [at % 4, at / 4 % 4, at / 16]) {
        let mut objects = vec![(OUTSIDE, PARAMETERS.to_owned())];
        for (stream, &source) in (0..).zip(&named) {
            objects.push((
                50 + stream,
                two_ways(30 + stream, 60 + stream, sources[source]),
            ));
        }
        let bytes = file(
            &objects,
            &[(50, 30), (50, 60), (51, 31), (51, 61), (52, 32), (52, 62)],
        );
        // Followed from each stream, three steps come to the object outside or run in a circle.
        let shown = |stream: usize| {
            let mut at = stream;
            for _ in 0..3 {
                at = named.get(at).copied().unwrap_or(at);
            }
            to(if at == 3 { 6 } else { 16 })
        };
        for order in &orders {
            let document = Document::open(bytes.clone()).expect("the table is exact");
            for &number in order {
                let answer = read(&document, number);
                if let Some(stream) = number.checked_sub(60) {
                    let stream = usize::try_from(stream).expect("one of three");
                    assert_eq!(answer, shown(stream), "{number} of {named:?} in {order:?}");
                } else {
                    assert!(
                        answer.as_dict().is_some(),
                        "{number} of {named:?} in {order:?}: {answer:?}"
                    );
                }
            }
        }
    }
}

/// **The one bound that leaves an answer to the order of asking, and the document says so.** Past
/// its allowance for refused decodes a document refuses every stream it has not decoded yet
/// (`doc/questions/A1870`), object streams among them. So an object is what it is alone, or it is
/// null in a document that [`Document::refuses_to_decode`] and has recorded the cut; it is never
/// another value, and never null without that (ADR 10271).
#[test]
fn an_answer_a_spent_allowance_withheld_is_never_silent() {
    const BOUND: usize = 4096;
    // Forty runs of 128 bytes (§7.4.5) come to more than the bound.
    let data = "8141".repeat(40);
    let bomb = format!(
        "<< /Type /ObjStm /N 1 /First 4 /Filter [/ASCIIHexDecode /RunLengthDecode] /Length {} >>\n\
         stream\n{data}>\nendstream",
        data.len() + 1
    );
    let mut objects: Vec<(u32, String)> = (10..16).map(|number| (number, bomb.clone())).collect();
    // `60 0 (a) `, through a filter: a stream with none is not decoded, and nothing refuses it.
    objects.push((
        50,
        "<< /Type /ObjStm /N 1 /First 5 /Filter /ASCIIHexDecode /Length 19 >>\nstream\n\
         363020302028612920>\nendstream"
            .to_owned(),
    ));
    let compressed: Vec<(u32, u32)> = (10..16)
        .map(|stream| (stream, 20 + stream))
        .chain([(50, 60)])
        .collect();
    let bytes = file(&objects, &compressed);
    let limits = Limits {
        max_stream_len: BOUND,
        ..Limits::default()
    };
    let mut withheld = 0;
    for before in 0..=6 {
        let document =
            Document::open_with_limits(bytes.clone(), limits).expect("the table is exact");
        for number in 30..30 + before {
            assert_eq!(read(&document, number), Object::Null, "{number}");
        }
        let answer = read(&document, 60);
        if document.refuses_to_decode() {
            assert_eq!(answer, Object::Null, "after {before}");
            assert!(
                document
                    .cuts()
                    .iter()
                    .any(|cut| cut.bound.name == "syntax/refused-decode-bytes"),
                "after {before}"
            );
            withheld += 1;
        } else {
            assert_eq!(answer, Object::String(b"a"[..].into()), "after {before}");
        }
    }
    assert!(withheld > 0, "the premise: the allowance is spent");
}

/// Reads object `number` for what the reading records.
fn read_and_drop(document: &Document, number: u32) {
    let _ = read(document, number);
}

/// **A row of streams each needing the next, longer than the reader follows**: the one asked for
/// first is not read with what the reader gave up on, and the ones near the end are read whole.
#[test]
fn a_row_of_streams_past_the_bound_reads_one_way() {
    const STREAMS: u32 = 90;
    let mut objects: Vec<(u32, String)> = (0..STREAMS)
        .map(|at| (100 + at, two_ways(300 + 2 * at, 301 + 2 * at, 302 + 2 * at)))
        .collect();
    objects.push((300 + 2 * STREAMS, PARAMETERS.to_owned()));
    let compressed: Vec<(u32, u32)> = (0..STREAMS)
        .flat_map(|at| [(100 + at, 300 + 2 * at), (100 + at, 301 + 2 * at)])
        .collect();
    let bytes = file(&objects, &compressed);
    let shown = |at: u32| 301 + 2 * at;
    let read = read_one_way(
        &bytes,
        &[
            shown(0),
            shown(20),
            shown(26),
            shown(27),
            shown(60),
            shown(89),
        ],
    );
    // The last 64 are read, each with its parameters.
    assert_eq!(
        read,
        [to(16), to(16), to(6), to(6), to(6), to(6)].to_vec(),
        "the first 26 need more than 64 streams"
    );
}

/// **An object at its own offset that names itself, or a row of streams, as its `/Length`** or as
/// what an object stream needs: no stream is a length (§7.3.8.2), however far its own is read.
#[test]
fn a_length_that_is_a_stream_reads_one_way() {
    const STREAMS: u32 = 80;
    // Each stated length but the last names a stream; the last names the integer 2.
    let mut objects: Vec<(u32, String)> = (0..STREAMS)
        .map(|at| {
            let next = 101 + at;
            (
                100 + at,
                format!("<< /Length {next} 0 R >>\nstream\nab endstream cd\nendstream"),
            )
        })
        .collect();
    objects.push((100 + STREAMS, "15".to_owned()));
    // Object 90's length is a member of a stream whose `/F` is object 90.
    objects.push((
        90,
        "<< /Length 30 0 R >>\nstream\nab endstream cd\nendstream".to_owned(),
    ));
    objects.push((50, plain(&[(30, "15")], "/F 90 0 R")));
    let bytes = file(&objects, &[(50, 30)]);
    let read = read_one_way(&bytes, &[100, 116, 117, 178, 179, 90, 30]);
    let lengths: Vec<Option<usize>> = read
        .iter()
        .map(|object| object.as_stream().map(|stream| stream.data.len()))
        .collect();
    assert_eq!(
        lengths,
        [Some(3), Some(3), Some(3), Some(3), Some(15), Some(3), None]
    );
}

/// **A stream past this reader's bound on one, named as parameters**: asked for itself it is null,
/// and that is not what the stream that names it is read with, before or after.
#[test]
fn a_stream_past_the_bound_reads_one_way_as_a_value() {
    let long = format!("<< /Length 900 >>\nstream\n{:900}\nendstream", "");
    let bytes = file(
        &[
            (30, long),
            (50, plain(&[(60, "(a)")], "/DecodeParms 30 0 R")),
        ],
        &[(50, 60)],
    );
    let limits = Limits {
        max_stream_len: 600,
        ..Limits::default()
    };
    // Table 5 has parameters be a dictionary, or an array of them, and a stream is neither.
    assert_eq!(
        read_one_way_within(&bytes, &[30, 60], limits),
        [Object::Null, Object::Null]
    );
}

/// **A file read by its headers**: what an object stream's dictionary names is not in the table
/// while the streams are being listed, and is read once it is.
#[test]
fn a_rebuilt_table_reads_what_was_asked_for_while_it_was_built() {
    let listed = plain(&[(60, "(a)")], "/DecodeParms 30 0 R");
    let held = plain(&[(30, "<< /Predictor 1 >>")], "");
    let bytes = format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n50 0 obj\n{listed}\nendobj\n\
         51 0 obj\n{held}\nendobj\ntrailer\n<< /Root 1 0 R /Size 90 >>\n"
    );
    let document = Document::open(bytes.into_bytes()).expect("a scan finds the catalog");
    assert!(document.was_recovered());
    assert!(matches!(read(&document, 30), Object::Dictionary(_)));
    assert_eq!(read(&document, 60), Object::String(b"a"[..].into()));
}

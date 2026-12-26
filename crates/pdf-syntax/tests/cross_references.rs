//! §7.5's cross-reference rules, one test per rule.
//!
//! These files are hand-built, which trap 4 in `doc/HANDOVER.md` warns against — and trap 8 is
//! why they are right here. A corpus finds what documents *contain*: the pdf.js corpus has three
//! documents that delete an object and none that deletes one still referenced, no document whose
//! `/W` array starts with a zero, and none that writes an entry type ISO 32000-2 does not define.
//! The tests distinguish valid-file requirements from explicitly identified recovery choices
//! for malformed files and recorded departures. Each uses a comparison where one can be — the
//! same document assembled two ways, differing only in the rule under test — because an
//! assertion about one file can pass for a reader that never applies the rule at all.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that does not open should fail loudly, and every fixture \
              here is a few hundred bytes, so no offset or object number can overflow"
)]

use std::fmt::Write as _;

use pdf_syntax::{Document, Object, ObjectId};

/// The three objects most fixtures here are built over: a catalogue, a page tree and one page.
const SKELETON: [&str; 3] = [
    "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
    "2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n",
    "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << >> >>\nendobj\n",
];

/// Object 4, which exists to be replaced, deleted or hidden by whichever rule is under test.
const SPARE: &str = "4 0 obj\n(the original)\nendobj\n";

/// Assembles a body from `%PDF-` onwards, returning it and the offset of each chunk.
fn body(chunks: &[&str]) -> (String, Vec<usize>) {
    // Several callers append binary cross-reference records after this shared body.
    let mut out = String::from("%PDF-1.7\n%\u{80}\u{81}\u{82}\u{83}\n");
    let mut offsets = Vec::new();
    for chunk in chunks {
        offsets.push(out.len());
        out.push_str(chunk);
    }
    (out, offsets)
}

/// Writes one classic subsection: its header, then one entry per `(first field, keyword)` pair.
///
/// The first field is an offset for an `n` entry and the next free object's number for an `f`
/// one, which is §7.5.4's own distinction and the reason this takes a number rather than an
/// offset.
fn subsection(out: &mut String, first: u32, entries: &[(usize, char)]) {
    let _ = writeln!(out, "{first} {}", entries.len());
    for (index, (field, kind)) in entries.iter().enumerate() {
        let generation = if first == 0 && index == 0 && *kind == 'f' {
            65535
        } else {
            0
        };
        let _ = writeln!(out, "{field:010} {generation:05} {kind} ");
    }
}

/// The classic table over the whole of `offsets`, plus its trailer, `startxref` and `%%EOF`.
fn classic_section(out: &mut String, offsets: &[usize], extra: &str) {
    classic_section_starting_at(out, 0, offsets, extra);
}

/// As [`classic_section`], with the subsection header's first object number given.
///
/// It is `0` for every well-formed file — §7.5.4 requires it of a file that has never been
/// incrementally updated — and a parameter here only so that one test can write it wrong.
fn classic_section_starting_at(out: &mut String, first: u32, offsets: &[usize], extra: &str) {
    let at = out.len();
    out.push_str("xref\n");
    let mut entries = vec![(0, 'f')];
    entries.extend(offsets.iter().map(|offset| (*offset, 'n')));
    subsection(out, first, &entries);
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R {extra}>>\nstartxref\n{at}\n%%EOF\n",
        offsets.len() + 1
    );
}

/// One cross-reference stream object, `number 0 obj … endobj`, holding Table 18 rows.
///
/// `index` is `/Index`'s first object number, or `None` to leave the entry out and take the
/// clause's `[0 Size]` default. `/W` is `[1 4 2]` except where a test's whole subject is a
/// different one.
fn xref_stream_object(
    number: u32,
    index: Option<u32>,
    entries: &[[u64; 3]],
    extra: &str,
    widths: [usize; 3],
) -> Vec<u8> {
    let mut data = Vec::new();
    for row in entries {
        for (width, value) in widths.iter().zip(row) {
            let bytes = value.to_be_bytes();
            data.extend_from_slice(bytes.get(8 - width..).unwrap_or_default());
        }
    }

    let index_entry = index.map_or_else(String::new, |first| {
        format!("/Index [{first} {}] ", entries.len())
    });
    let dict = format!(
        "{number} 0 obj\n<< /Type /XRef /Size {} {index_entry}\
         /W [{} {} {}] {extra}/Length {} >>\nstream\n",
        number + 1,
        widths[0],
        widths[1],
        widths[2],
        data.len()
    );
    let mut bytes = dict.into_bytes();
    bytes.extend_from_slice(&data);
    bytes.extend_from_slice(b"\nendstream\nendobj\n");
    bytes
}

/// **A type 1 entry whose `/W` states no offset field locates nothing.**
///
/// Table 17 says a zero width means the field "shall not be present in the stream, and the
/// default value shall be used, if there is one". Table 18 as printed gives the type 1 entry's
/// byte offset "Default value: 0", and Errata Collection 3's Issue #500 strikes that sentence:
/// an object at byte offset zero is the file's header, and a default that places every
/// uncompressed object there is not a default but a wrong answer. With the sentence gone the
/// field has no default, so a `/W` of `[1 0 1]` describes a stream that cannot say where any
/// of its type 1 objects are, and the reader refuses the section rather than reading each of
/// them at offset zero — which sends `Document::open` to §C.4's rebuild, where the body's own
/// headers answer.
///
/// Calibrated per trap 13: with `entry_location`'s zero default put back, the section is
/// believed, every type 1 entry is at offset zero, and the assertion that the table was
/// *refused* fails.
#[test]
fn a_type_1_entry_with_no_offset_field_locates_nothing() {
    let document = Document::open(skeleton_with_xref_stream([1, 0, 1], true))
        .expect("the body is intact, so the rebuild finds every object");
    assert!(
        document.was_recovered(),
        "a section whose type 1 entries state no offset is refused, not read at offset zero"
    );
    assert!(
        object(&document, 3).as_dict().is_some(),
        "and the objects are found by the rebuild"
    );
    // The control: the same document with the offset field present is read as written.
    let stated = open(skeleton_with_xref_stream([1, 2, 1], true));
    assert!(object(&stated, 3).as_dict().is_some());
}

/// Opens a document, insisting the cross-reference table was the thing that was read.
///
/// Every fixture here is intact, so a rebuild means the table was rejected — and a rebuilt table
/// answers most of these questions by scanning the body, which is the reader whose behaviour
/// these tests exist to distinguish from the specification's.
fn open(bytes: Vec<u8>) -> Document {
    let document = Document::open(bytes).expect("the fixture's objects are all intact");
    assert!(
        !document.was_recovered(),
        "the table is well formed and must be the thing that was read"
    );
    document
}

/// The object numbered `number`, resolved.
fn object(document: &Document, number: u32) -> Object {
    document.get(ObjectId {
        number,
        generation: 0,
    })
}

/// ISO 32000-2 §7.5.1: which copy of an object is read is the table's answer, not the body's.
///
/// > Reading a non-linearized file in a serial manner is not reliable because of the way objects
/// > are to be processed after an incremental update.
///
/// The file below writes object 4 twice and points its one cross-reference section at the
/// *first* copy. A reader that takes the body's order — the last definition wins, which is what
/// `scan_for_objects` does and what a serial reader would do — returns the second.
#[test]
fn the_table_decides_which_copy_of_an_object_is_read_rather_than_the_bodys_order() {
    let (mut out, offsets) = body(&[
        SKELETON[0],
        SKELETON[1],
        SKELETON[2],
        SPARE,
        "4 0 obj\n(the later copy)\nendobj\n",
    ]);
    // The first four offsets: the later copy of object 4 sits in the body unreferenced.
    classic_section(&mut out, &offsets[..4], "");

    let document = open(out.into_bytes());
    assert_eq!(
        object(&document, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the original".to_vec()),
        "the table names the first copy, so that is the object"
    );
}

/// ISO 32000-2 §7.5.3: the body is reached through the table and never sequentially.
///
/// > The body of a PDF file shall consist of a sequence of indirect objects
///
/// An object written into the body but absent from the table is not an object of this document.
/// The pair below differs only in whether the table lists it.
#[test]
fn a_body_object_the_table_does_not_list_is_not_reachable() {
    let build = |listed: bool| {
        let (mut out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
        let listed_count = if listed { 4 } else { 3 };
        classic_section(&mut out, &offsets[..listed_count], "");
        out.into_bytes()
    };

    assert!(
        object(&open(build(true)), 4).as_string().is_some(),
        "listed, object 4 is the string the body holds"
    );
    assert!(
        object(&open(build(false)), 4).is_null(),
        "unlisted, the same bytes in the same place are not an object of this document"
    );
}

/// A file states which object a cross-reference entry describes twice. §7.5.4:
///
/// > The two integers denote (respectively) the object number of the first object in this
/// > subsection and the number of entries in the subsection.
///
/// and §7.3.10, of the object those bytes turn out to hold:
///
/// > The definition of an indirect object in a PDF file shall consist of its object number and
/// > generation number (separated by white-space), followed by the value of the object bracketed
/// > between the keywords obj and endobj
///
/// The pair below is one document written two ways, differing in nothing but the subsection
/// header: `0 5` in one and `1 5` in the other, over the same five entries. Under the second the
/// catalogue's entry is filed under object 2, the page tree's under 3, and every reference in
/// the file misses by one — so a reader that believes the header alone finds a page tree where
/// it expects a catalogue and has no document at all.
///
/// `issue7229.pdf` is that file. Its first section declares `1 7` and lists seven entries
/// beginning with object 0's free entry, which §7.5.4 says is "[t]he first entry in the table
/// (object number 0)"; the reader drew the *second* page as the first for the project's whole
/// life, and page two not at all.
#[test]
fn a_subsection_displaced_by_one_is_realigned_by_the_objects_own_headers() {
    let build = |first: u32| {
        let (mut out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
        classic_section_starting_at(&mut out, first, &offsets, "");
        out.into_bytes()
    };

    for first in [0, 1] {
        let document = open(build(first));
        assert_eq!(
            object(&document, 4).as_string().map(<[u8]>::to_vec),
            Some(b"the original".to_vec()),
            "subsection header {first}: object 4 is the string the body files under 4"
        );
        assert!(
            document.catalog().is_ok(),
            "subsection header {first}: the catalogue is object 1, whatever the header says"
        );
    }
}

/// One disproved entry is not a displaced subsection.
///
/// The realignment above shifts a whole subsection, so it must not fire on the evidence of a
/// single entry — a stale offset in an otherwise sound table would then take every object with
/// it. This file's second subsection has exactly one entry, filed under object 5 and pointing at
/// object 4; the body holds both. A reader that shifted on one witness would answer object 4's
/// string for object 5, and one that stopped at the mismatch would answer null. What the entry's
/// own object says wins, so object 5 is object 5.
#[test]
fn a_single_entry_pointing_at_another_object_is_resolved_by_its_own_header() {
    const FIFTH: &str = "5 0 obj\n(the fifth)\nendobj\n";
    let (mut out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE, FIFTH]);
    let at = out.len();
    out.push_str("xref\n");
    let mut entries = vec![(0, 'f')];
    entries.extend(offsets.iter().take(4).map(|offset| (*offset, 'n')));
    subsection(&mut out, 0, &entries);
    // Object 5's entry, pointing one object short of it.
    subsection(&mut out, 5, &[(offsets[3], 'n')]);
    let _ = write!(
        out,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );

    let document = open(out.into_bytes());
    assert_eq!(
        object(&document, 5).as_string().map(<[u8]>::to_vec),
        Some(b"the fifth".to_vec()),
        "object 5's own header is what says where object 5 is"
    );
    assert_eq!(
        object(&document, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the original".to_vec()),
        "and object 4, whose entry was right, is untouched"
    );
}

/// ISO 32000-2 §7.5.6: an update that *deletes* an object is a copy like any other.
///
/// > A cross-reference section for an incremental update shall contain entries only for objects
/// > that have been changed, replaced, or deleted. Deleted objects shall be left unchanged in
/// > the PDF file, but shall be marked as deleted by means of their cross-reference entries.
///
/// > the most recent copy of each object shall be the one accessed from the PDF file
///
/// A deletion is written as an `f` entry over an in-use one, and the object's *bytes are still
/// there* — which is why dropping free entries rather than recording them lets the older
/// section's offset win and resurrects what the file deleted. Three corpus documents do this
/// (`prefilled_f1040.pdf` deletes three form-field appearance streams, `issue13520.pdf` an
/// image), and in all three nothing references what was deleted, so no page changed: the rule is
/// here on the clause's evidence rather than on a picture's.
///
/// The three cases are one test because only their contrast is meaningful — replaced, deleted
/// and untouched are the three things an update section can say about an object.
#[test]
fn an_incremental_update_that_deletes_an_object_is_not_undone_by_the_older_section() {
    let build = |update: &dyn Fn(&mut String, usize)| {
        let (mut out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
        let first_at = out.len();
        classic_section(&mut out, &offsets, "");
        update(&mut out, first_at);
        out.into_bytes()
    };

    let untouched = build(&|_, _| ());
    assert_eq!(
        object(&open(untouched), 4).as_string().map(<[u8]>::to_vec),
        Some(b"the original".to_vec()),
        "with one section object 4 is what the body holds"
    );

    let replaced = build(&|out, previous| {
        let at = out.len();
        out.push_str("4 0 obj\n(the replacement)\nendobj\n");
        let second_at = out.len();
        out.push_str("xref\n");
        subsection(out, 4, &[(at, 'n')]);
        let _ = write!(
            out,
            "trailer\n<< /Size 5 /Root 1 0 R /Prev {previous} >>\nstartxref\n{second_at}\n%%EOF\n"
        );
    });
    assert_eq!(
        object(&open(replaced), 4).as_string().map(<[u8]>::to_vec),
        Some(b"the replacement".to_vec()),
        "an update that replaces an object is read from the newest section"
    );

    let deleted = build(&|out, previous| {
        let second_at = out.len();
        out.push_str("xref\n");
        // Link the deleted object into the free list and increment its next-use generation.
        subsection(out, 0, &[(4, 'f')]);
        out.push_str("4 1\n0000000000 00001 f \n");
        let _ = write!(
            out,
            "trailer\n<< /Size 5 /Root 1 0 R /Prev {previous} >>\nstartxref\n{second_at}\n%%EOF\n"
        );
    });
    let document = open(deleted);
    assert!(
        object(&document, 4).is_null(),
        "an update that deletes an object must not be undone by the section it updates"
    );
    assert!(
        document.catalog().is_ok(),
        "and everything the update did not mention is untouched"
    );
}

/// ISO 32000-2 §7.5.6: an update appended to a file leaves the older revision as readable as it
/// was, the object the older section left to its own header included.
///
/// > When updating a PDF file incrementally, changes shall be appended to the end of the file,
/// > leaving its original contents intact.
///
/// The catalog's entry states neither `n` nor `f`, so the catalog is found by its own header;
/// object 4 before it is a stream whose `/Length` overruns and which has no `endstream`. The file
/// as first written gives the header scan the catalog, because no `endstream` follows object 4's
/// data. The update appends a stream that does end in `endstream`, and a scan that searched object
/// 4's data up to it would step over the older section and the catalog's header (ADR 7709).
#[test]
fn an_update_does_not_hide_a_catalog_the_older_section_left_to_its_header() {
    let build = |update: bool| {
        let damaged = "4 0 obj\n<< /Length 999 >>\nstream\nnot closed\nendobj\n";
        let (mut out, offsets) = body(&[damaged, SKELETON[0], SKELETON[1], SKELETON[2]]);
        let first_at = out.len();
        out.push_str("xref\n");
        subsection(
            &mut out,
            0,
            &[
                (0, 'f'),
                (offsets[1], 'x'),
                (offsets[2], 'n'),
                (offsets[3], 'n'),
                (offsets[0], 'n'),
            ],
        );
        let _ = write!(
            out,
            "trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{first_at}\n%%EOF\n"
        );
        if update {
            let at = out.len();
            out.push_str("5 0 obj\n<< /Length 6 >>\nstream\nclosed\nendstream\nendobj\n");
            let second_at = out.len();
            out.push_str("xref\n");
            subsection(&mut out, 5, &[(at, 'n')]);
            let _ = write!(
                out,
                "trailer\n<< /Size 6 /Root 1 0 R /Prev {first_at} >>\nstartxref\n{second_at}\n\
                 %%EOF\n"
            );
        }
        Document::open(out.into_bytes()).expect("the fixture opens")
    };
    let first = build(false);
    assert!(
        first.xref().declared_and_unread(1),
        "the catalog's entry is declared and unread"
    );
    assert!(
        first.catalog().is_ok(),
        "as first written, the catalog is found by its header"
    );
    let updated = build(true);
    assert!(
        updated.xref().declared_and_unread(1),
        "the update does not describe the catalog"
    );
    assert!(
        updated.catalog().is_ok(),
        "an appended stream does not carry object 4's data over the older revision"
    );
    assert!(
        object(&updated, 5).as_stream().is_some(),
        "and the update's own object is read"
    );
}

/// ISO 32000-2 §7.5.7: an object stream's objects are at `/First` plus their own offset.
///
/// > A PDF processor shall rely on the First entry in the stream dictionary to locate the first
/// > object.
///
/// The pair below packs a page tree into an object stream twice over, differing only in a decoy
/// object between the header's last pair and `/First`. A reader that takes the first object as
/// beginning where the pairs end reads the decoy and has no page tree — and it reads it
/// *silently*, because the decoy is a perfectly good PDF object.
#[test]
fn an_object_stream_locates_its_objects_at_first_plus_their_own_offset() {
    let build = |padding: &str| {
        let pages = "<< /Type /Pages /Count 1 /Kids [4 0 R] >>";
        let page = "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 10 10] /Resources << >> >>";
        let header = format!("3 0 4 {} ", pages.len() + 1);
        let data = format!("{header}{padding}{pages} {page}");
        let first = header.len() + padding.len();

        let (out, offsets) = body(&[
            "1 0 obj\n<< /Type /Catalog /Pages 3 0 R >>\nendobj\n",
            &format!(
                "2 0 obj\n<< /Type /ObjStm /N 2 /First {first} /Length {} >>\nstream\n{data}\n\
                 endstream\nendobj\n",
                data.len()
            ),
        ]);
        let mut bytes = out.into_bytes();

        // Objects 3 and 4 are at indices 0 and 1 of object 2, which only a cross-reference
        // stream can say — a classic table has no way to name a location inside another object.
        let stream_at = bytes.len();
        let entries: [[u64; 3]; 6] = [
            [0, 0, 65535],
            [1, offset_of(offsets[0]), 0],
            [1, offset_of(offsets[1]), 0],
            [2, 2, 0],
            [2, 2, 1],
            [1, offset_of(stream_at), 0],
        ];
        bytes.extend_from_slice(&xref_stream_object(
            5,
            Some(0),
            &entries,
            "/Root 1 0 R ",
            [1, 4, 2],
        ));
        bytes.extend_from_slice(format!("startxref\n{stream_at}\n%%EOF\n").as_bytes());
        bytes
    };

    for padding in ["", "(a decoy) "] {
        let document = open(build(padding));
        let catalog = document.catalog().expect("/Root");
        let pages = document.get_key(&catalog, "Pages").as_dict().cloned();
        let pages = pages.unwrap_or_else(|| {
            panic!("the page tree is in the object stream, padding {padding:?}")
        });
        assert_eq!(
            document.get_key(&pages, "Count").as_integer(),
            Some(1),
            "and /First is what says where it starts, padding {padding:?}"
        );
    }
}

/// ISO 32000-2 §7.5.8: a cross-reference stream is the same information in another shape.
///
/// > Each cross-reference stream contains the information equivalent to the cross-reference
/// > table … and trailer … for one cross-reference section
///
/// So the same document written both ways must be the same document, which is the strongest
/// form this claim has: one function reads both, chosen by whether the `startxref` offset
/// begins with the `xref` keyword.
#[test]
fn a_cross_reference_stream_and_a_classic_table_describe_the_same_document() {
    let from_stream = open(skeleton_with_xref_stream([1, 4, 2], true));
    let from_table = open({
        let (mut out, offsets) = body(&SKELETON);
        classic_section(&mut out, &offsets, "");
        out.into_bytes()
    });

    for document in [&from_stream, &from_table] {
        let catalog = document.catalog().expect("/Root resolves");
        let pages = document
            .get_key(&catalog, "Pages")
            .as_dict()
            .cloned()
            .expect("the page tree is reachable");
        assert_eq!(
            document.get_key(&pages, "Count").as_integer(),
            Some(1),
            "and it holds one page"
        );
    }
}

/// ISO 32000-2 §7.5.8.1: the stream's own dictionary is the trailer.
///
/// > with the exception of the startxref address, %%EOF segment and comments, a PDF file may be
/// > entirely a sequence of objects
///
/// There is no `trailer` keyword anywhere in this file, so `/Root` can only have come from the
/// stream's own dictionary. A reader that looks for the keyword finds nothing and has no
/// catalogue.
#[test]
fn a_cross_reference_streams_own_dictionary_is_the_trailer() {
    let bytes = skeleton_with_xref_stream([1, 4, 2], true);
    assert!(
        !bytes.windows(7).any(|window| window == b"trailer"),
        "the fixture must not contain the keyword whose absence is the point"
    );
    let document = open(bytes);
    assert!(
        document.catalog().is_ok(),
        "/Root comes from the stream's dictionary"
    );
}

/// ISO 32000-2 §7.5.8.2: a rebuild takes its trailer from the cross-reference *stream*.
///
/// §C.4 licenses the rebuild — "[w]hen a PDF processor reads a PDF file with a damaged or missing
/// cross-reference table, it may attempt to rebuild the table by scanning all the objects in the
/// file" — and §7.5.8.1 says why scanning for the `trailer` keyword cannot finish the job:
///
/// > For PDF files that use cross-reference streams entirely … the keywords xref and trailer shall
/// > no longer be used.
///
/// So the trailer of such a file is somewhere else, and §7.5.8.2 says where:
///
/// > Cross-reference streams shall contain the required entries and may contain the optional
/// > entries shown in "Table 17 -Additional entries specific to a cross-reference stream
/// > dictionary" in addition to the entries common to all streams ("Table 5 -Entries common to all
/// > stream dictionaries") and trailer dictionaries ("Table 15 -Entries in the file trailer
/// > dictionary").
///
/// **Each half is a pair differing only in the `startxref` address**, because the rule is that the
/// two answers agree: an entry the trailer states cannot depend on the offset being right.
///
/// `/Root` alone does not discriminate — a reader that scans for `/Type /Catalog` finds it without
/// reading a trailer at all — so the first half asks for `/Info`, which nothing but the trailer
/// names, and the second asks the question that decides whether the file is readable: opened as
/// though they were not encrypted, both witnesses in `doc/checks/fixed-documents.toml` return
/// every string and stream as ciphertext with nothing reported (ADR 0781).
#[test]
fn a_rebuild_takes_its_trailer_from_the_cross_reference_stream() {
    for addressed in [true, false] {
        let bytes = skeleton_with_xref_stream_addressed([1, 4, 2], true, "/Info 3 0 R ", addressed);
        assert!(
            !bytes.windows(7).any(|window| window == b"trailer"),
            "the fixture must not contain the keyword whose absence is the point"
        );
        let document = Document::open(bytes).expect("the fixture's objects are all intact");
        assert_eq!(
            document.was_recovered(),
            !addressed,
            "the wrong address is what sends this document down §C.4's rebuild"
        );
        assert!(
            document.catalog().is_ok(),
            "/Root comes from the stream's dictionary either way"
        );
        assert!(
            document.trailer().get("Info").is_some(),
            "the whole of Table 15 comes with it, not only /Root"
        );
    }

    for addressed in [true, false] {
        let bytes = skeleton_with_xref_stream_addressed(
            [1, 4, 2],
            true,
            "/Encrypt << /Filter /Fictional >> ",
            addressed,
        );
        let Err(refusal) = Document::open(bytes) else {
            panic!("§7.6.1 makes a handler this reader does not implement a refusal");
        };
        assert!(
            matches!(
                refusal,
                pdf_syntax::SyntaxError::UnsupportedEncryption { .. }
            ),
            "an encrypted document must not open as though it were plaintext, \
             whether or not its startxref is right: got {refusal:?}"
        );
    }
}

/// ISO 32000-2 §7.5.8.2: `/Index` is optional and defaults to the whole file.
///
/// > Default value: [0 Size ].
///
/// The pair below is the same table written with the default left implicit and then stated.
#[test]
fn an_absent_index_covers_object_zero_to_size() {
    for stated in [false, true] {
        let document = open(skeleton_with_xref_stream([1, 4, 2], stated));
        assert!(
            document.catalog().is_ok(),
            "with /Index {} the same four entries are read",
            if stated { "stated" } else { "left out" }
        );
    }
}

/// ISO 32000-2 §7.5.8.2, Table 17: a zero width means the field is absent and takes its default.
///
/// > A value of zero for an element in the W array indicates that the corresponding field shall
/// > not be present in the stream, and the default value shall be used, if there is one.
///
/// > If the first element is zero, the type field shall not be present, and shall default to
/// > Type 1.
///
/// A default only ever exercised by a file that also writes the value is a default nobody
/// implements, so this fixture writes no type field at all: every entry is type 1 because the
/// clause says so. Object 0's free entry becomes an in-use one pointing at byte zero, which is
/// what the clause requires of a file writing `/W [0 …]` and is part of why no producer does.
#[test]
fn a_zero_first_field_width_defaults_every_entry_to_type_one() {
    let document = open(skeleton_with_xref_stream([0, 2, 1], true));
    let catalog = document
        .catalog()
        .expect("every entry is type 1, so the catalogue is at an offset");
    assert!(document.get_key(&catalog, "Pages").as_dict().is_some());
}

/// ISO 32000-2 §7.5.8.2, Table 17: a field is as wide as `/W` says, and `/W` has no maximum.
///
/// > The sum of the items shall be the total length of each entry; it can be used with the Index
/// > array to determine the starting position of each subsection.
///
/// Nothing in the clause bounds an element of `/W` at the width of any particular integer, so a
/// nine-byte offset field is a thing a file may state and a reader must read. The pair below
/// writes object 4's offset in nine bytes twice, differing only in the leading byte the extra
/// width makes room for:
///
/// - `00` — the same number an eight-byte field would have carried, and the object is there;
/// - `01` — the same number plus 2^64, which is no offset in any file.
///
/// The second is where the clause stops and a choice begins, and this project's choice is
/// recorded beside the code that makes it (`xref::big_endian`): **the value clamps rather than
/// wrapping**, so the entry states an offset past the end of every file. A reader that let the
/// arithmetic wrap would land on the object, believe the table and say nothing — which is why
/// the two arms are one test. An assertion about the first alone passes for a reader that does
/// not read the ninth byte at all.
#[test]
fn a_field_wider_than_a_u64_clamps_rather_than_wrapping_round_to_a_plausible_offset() {
    let build = |leading: u8| {
        let (out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
        let mut bytes = out.into_bytes();
        let stream_at = bytes.len();

        // `/W [1 9 2]`, so the middle field is written by hand: the helper above right-aligns a
        // `u64`, which has one byte too few for this.
        let mut data = Vec::new();
        for (kind, offset, third) in [
            (0u8, 0u64, 65535u16),
            (1, offset_of(offsets[0]), 0),
            (1, offset_of(offsets[1]), 0),
            (1, offset_of(offsets[2]), 0),
            (1, offset_of(offsets[3]), 0),
            (1, offset_of(stream_at), 0),
        ] {
            data.push(kind);
            // Object 4 is the one whose ninth byte the arms differ in; every other entry keeps
            // the zero that makes nine bytes state what eight would have.
            data.push(if offset == offset_of(offsets[3]) {
                leading
            } else {
                0
            });
            data.extend_from_slice(&offset.to_be_bytes());
            data.extend_from_slice(&third.to_be_bytes());
        }

        let dict = format!(
            "5 0 obj\n<< /Type /XRef /Size 6 /Index [0 6] /W [1 9 2] /Root 1 0 R \
             /Length {} >>\nstream\n",
            data.len()
        );
        bytes.extend_from_slice(dict.as_bytes());
        bytes.extend_from_slice(&data);
        bytes.extend_from_slice(b"\nendstream\nendobj\n");
        bytes.extend_from_slice(format!("startxref\n{stream_at}\n%%EOF\n").as_bytes());
        bytes
    };

    let exact = open(build(0));
    assert_eq!(
        object(&exact, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the original".to_vec()),
        "a nine-byte field whose leading byte is zero states the offset an eight-byte one would"
    );
    assert!(
        exact.misfiled_objects().is_empty(),
        "and the table is believed, because it is right"
    );

    let overlong = open(build(1));
    assert_eq!(
        object(&overlong, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the original".to_vec()),
        "the object is still reachable — `Document::load_by_header` repairs a disproved entry"
    );
    assert_eq!(
        overlong.misfiled_objects(),
        vec![4],
        "and it is repaired *out loud*: a clamped field is an offset no object is at, so the \
         entry is disproved and reported. A reader whose arithmetic wrapped would land on the \
         object, believe the table and report nothing, which is the whole difference the ninth \
         byte makes"
    );
}

/// ISO 32000-2 §7.5.8.3: an entry type the standard does not define resolves to null.
///
/// > In PDF 1.5 through PDF 2.0, only types 0, 1, and 2 are allowed. Any other value shall be
/// > interpreted as a reference to the null object, thus permitting new entry types to be
/// > defined in the future.
///
/// "Interpreted as" rather than "ignored": the entry is a statement the section makes, so an
/// older section must not answer instead. The pair below writes object 4 in use in the first
/// section and then, in an update, as an entry of a type this version of PDF has no meaning for.
#[test]
fn an_entry_type_the_standard_does_not_define_is_the_null_object() {
    for (kind, names_the_object) in [(1u64, true), (7, false)] {
        let (mut out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
        let first_at = out.len();
        classic_section(&mut out, &offsets, "");

        // The update says only what object 4 now is.
        let mut bytes = out.into_bytes();
        let stream_at = bytes.len();
        let entries = [[kind, offset_of(offsets[3]), 0]];
        bytes.extend_from_slice(&xref_stream_object(
            5,
            Some(4),
            &entries,
            &format!("/Root 1 0 R /Prev {first_at} "),
            [1, 4, 2],
        ));
        bytes.extend_from_slice(format!("startxref\n{stream_at}\n%%EOF\n").as_bytes());

        let document = open(bytes);
        assert_eq!(
            object(&document, 4).as_string().is_some(),
            names_the_object,
            "an entry of type {kind} should {} the object",
            if names_the_object { "name" } else { "not name" }
        );
    }
}

/// ISO 32000-2 §7.5.8.4: a hybrid-reference file's `/XRefStm` outranks the previous section.
///
/// > When the PDF reader searches for an object, if an entry is not found in any given standard
/// > cross-reference section, the search shall proceed to a cross-reference stream specified by
/// > the XRefStm entry before looking in the previous cross-reference section (the Prev entry in
/// > the trailer).
///
/// > A PDF reader shall look in the cross-reference stream first, find the object there, and
/// > shall ignore the free entry in the previous section.
///
/// The clause's own example in miniature: the newest table says nothing about object 4, the
/// section before it marks the object free, and the stream says where it is. Both halves of the
/// rule are under test — the ordering, and that the free entry loses to the stream. This is the
/// one place where §7.5.6's rule about deletions has to *not* apply, so it is also the test that
/// says the two orderings compose rather than fight.
#[test]
fn a_hybrid_reference_file_finds_through_xrefstm_what_a_previous_section_marks_free() {
    let (mut out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
    let main_at = out.len();
    classic_section(&mut out, &offsets, "");
    let hidden_at = out.len();
    out.push_str("xref\n");
    subsection(&mut out, 4, &[(0, 'f')]);
    let _ = write!(
        out,
        "trailer\n<< /Size 5 /Root 1 0 R /Prev {main_at} >>\nstartxref\n{hidden_at}\n%%EOF\n"
    );

    let mut bytes = out.into_bytes();
    let stream_at = bytes.len();
    let entries = [
        [1u64, offset_of(offsets[3]), 0], // object 4's live answer
        [1, offset_of(stream_at), 0],     // object 5's required self-entry
    ];
    bytes.extend_from_slice(&xref_stream_object(5, Some(4), &entries, "", [1, 4, 2]));
    let table_at = bytes.len();
    let tail = format!(
        "xref\n0 0\ntrailer\n<< /Size 6 /Root 1 0 R /XRefStm {stream_at} /Prev {hidden_at} >>\nstartxref\n{table_at}\n%%EOF\n"
    );
    bytes.extend_from_slice(tail.as_bytes());

    let document = open(bytes);
    assert_eq!(
        object(&document, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the original".to_vec())
    );
    assert!(document.get(ObjectId::new(5, 0)).as_stream().is_some());
}

/// ISO 32000-2 §7.5.8.4: a hybrid section's *own* free entry is found before its `/XRefStm`.
///
/// > When the PDF reader searches for an object, if an entry is not found in any given standard
/// > cross-reference section, the search shall proceed to a cross-reference stream specified by
/// > the XRefStm entry before looking in the previous cross-reference section (the Prev entry in
/// > the trailer).
///
/// The stream is consulted where the section states no entry, and a free entry is an entry: the
/// clause's NOTE describes the free entry "in some previous section", which the test above covers,
/// and says nothing that moves the stream ahead of the section that names it. So where the newest
/// table itself marks object 4 free and its own stream places the object, the literal order
/// decides, and the object is deleted. A reader that let the stream win here would have made a
/// decision the clause does not state, and this test is what makes that change a decision.
#[test]
fn a_hybrid_sections_own_free_entry_is_found_before_its_own_xrefstm() {
    let (mut out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
    let main_at = out.len();
    classic_section(&mut out, &offsets, "");

    let mut bytes = out.into_bytes();
    let stream_at = bytes.len();
    let entries = [
        [1u64, offset_of(offsets[3]), 0], // object 4, where the stream says it is
        [1, offset_of(stream_at), 0],     // object 5's required self-entry
    ];
    bytes.extend_from_slice(&xref_stream_object(5, Some(4), &entries, "", [1, 4, 2]));
    let table_at = bytes.len();
    let tail = format!(
        "xref\n4 1\n0000000000 00001 f \ntrailer\n<< /Size 6 /Root 1 0 R /XRefStm {stream_at} /Prev {main_at} >>\nstartxref\n{table_at}\n%%EOF\n"
    );
    bytes.extend_from_slice(tail.as_bytes());

    let document = open(bytes);
    assert_eq!(
        object(&document, 4),
        Object::Null,
        "the section's own free entry"
    );
    assert!(
        document.get(ObjectId::new(5, 0)).as_stream().is_some(),
        "control: the stream itself was read"
    );
}

/// The skeleton written with a cross-reference stream rather than a classic table.
///
/// `widths` is `/W`, and `stated` decides whether `/Index` is written or left to its default.
/// The stream carries an entry for itself, which §7.5.8.3 requires: "an entry for it shall exist
/// in either a cross-reference stream (usually itself) or in a cross-reference table".
fn skeleton_with_xref_stream(widths: [usize; 3], stated: bool) -> Vec<u8> {
    skeleton_with_xref_stream_addressed(widths, stated, "", true)
}

/// The same skeleton, with `extra` added to the stream's dictionary and a `startxref` that can be
/// made wrong.
///
/// A wrong one is what sends [`Document::open`] down §C.4's rebuild, and the entries the stream's
/// dictionary states are then all that distinguishes a reader which knows §7.5.8.2 from one which
/// finds `/Root` by looking for a catalogue and calls that a trailer.
fn skeleton_with_xref_stream_addressed(
    widths: [usize; 3],
    stated: bool,
    extra: &str,
    addressed: bool,
) -> Vec<u8> {
    let (out, offsets) = body(&SKELETON);
    let mut bytes = out.into_bytes();
    let stream_at = bytes.len();

    let entries: [[u64; 3]; 5] = [
        [0, 0, 65535],
        [1, offset_of(offsets[0]), 0],
        [1, offset_of(offsets[1]), 0],
        [1, offset_of(offsets[2]), 0],
        [1, offset_of(stream_at), 0],
    ];
    let index = if stated { Some(0) } else { None };
    bytes.extend_from_slice(&xref_stream_object(
        4,
        index,
        &entries,
        &format!("/Root 1 0 R {extra}"),
        widths,
    ));
    // Wrong by one object: an offset that lands on `2 0 obj` names a dictionary that is not a
    // cross-reference section at all, which is the shape the witnesses below have.
    let at = if addressed { stream_at } else { offsets[1] };
    bytes.extend_from_slice(format!("startxref\n{at}\n%%EOF\n").as_bytes());
    bytes
}

/// A body offset as a Table 18 field.
fn offset_of(offset: usize) -> u64 {
    u64::try_from(offset).expect("every fixture here is a few hundred bytes")
}

/// §7.5.7's compressed objects, when the stream carrying them decodes only in part.
///
/// The clause states where each object *ends* as well as where it begins — "[t]he byte offsets
/// shall be in increasing order", and NOTE 7 (2020):
///
/// > processing of each object in an object stream starts at the specified byte offset in the
/// > decompressed stream and ends prior to the byte offset of the next object or when the end of
/// > stream is encountered.
///
/// So an object whose stated end the decoded prefix carries is whole and is the producer's own,
/// and the *last* object's end is the end of the stream — which a damaged decode has not reached.
/// Reading it anyway is what ADR 0366 refuses: a truncated token still parses, so the number
/// would name a value the producer never wrote.
///
/// **The pair differs in one bit**, RFC 1951's BFINAL on the single stored block, so the two
/// files carry the same bytes and only one of them says it is finished. No document on this disk
/// makes the comparison — the crawl's damaged object streams lose their *header* rather than
/// their last object — which is trap 8's own case for building it.
#[test]
fn an_object_a_damaged_object_stream_does_not_wholly_carry_is_not_read() {
    let build = |complete: bool| {
        let bodies = ["<< /A 5 >>\n", "(six)\n"];
        let mut header = String::new();
        let mut at = 0usize;
        for (number, part) in [(5u32, bodies[0]), (6, bodies[1])] {
            let _ = write!(header, "{number} {at} ");
            at += part.len();
        }
        let first = header.len();
        let payload = format!("{header}{}{}", bodies[0], bodies[1]).into_bytes();
        let data = zlib_stored(&payload, complete);

        let (out, offsets) = body(&SKELETON);
        let mut bytes = out.into_bytes();
        let object_stream_at = bytes.len();
        bytes.extend_from_slice(
            format!(
                "4 0 obj\n<< /Type /ObjStm /N 2 /First {first} /Filter /FlateDecode \
                 /Length {} >>\nstream\n",
                data.len()
            )
            .as_bytes(),
        );
        bytes.extend_from_slice(&data);
        bytes.extend_from_slice(b"\nendstream\nendobj\n");

        let stream_at = bytes.len();
        let entries: [[u64; 3]; 7] = [
            [0, 0, 65535],
            [1, offset_of(offsets[0]), 0],
            [1, offset_of(offsets[1]), 0],
            [1, offset_of(offsets[2]), 0],
            [1, offset_of(object_stream_at), 0],
            [2, 4, 0],
            [2, 4, 1],
        ];
        bytes.extend_from_slice(&xref_stream_object(
            7,
            Some(0),
            &entries,
            "/Root 1 0 R ",
            [1, 4, 2],
        ));
        bytes.extend_from_slice(format!("startxref\n{stream_at}\n%%EOF\n").as_bytes());
        bytes
    };

    let whole = open(build(true));
    assert!(
        object(&whole, 5).as_dict().is_some(),
        "the first compressed object is a dictionary"
    );
    assert_eq!(
        object(&whole, 6).as_string().map(<[u8]>::to_vec),
        Some(b"six".to_vec()),
        "and the second is the string the stream carries"
    );
    assert!(
        whole.objects_lost_to_damage().is_empty(),
        "a complete stream loses nothing"
    );

    let damaged = open(build(false));
    // Asked for before the record is read, because nothing expands an object stream until an
    // object inside it is wanted — which is `CLAUDE.md`'s startup rule and the reason the
    // sentence a host says about this cannot be said when the file opens.
    assert!(
        object(&damaged, 6).is_null(),
        "the last object's end is the end of the stream, which this decode never reached, so it \
         is not read: a value taken from bytes that stop early is not the producer's"
    );
    assert!(
        object(&damaged, 5).as_dict().is_some(),
        "and the object the prefix wholly carries is still read — the same bytes in the same \
         place, with the next offset as their end"
    );
    assert!(
        damaged.objects_lost_to_damage().objects.contains(&6),
        "and the reader can say what it did not read"
    );
}

/// §7.5.8's own arithmetic for how long a cross-reference stream is, and what a short one loses.
///
/// Table 17 states it of `/W`: "[t]he sum of the items shall be the total length of each entry;
/// it can be used with the Index array to determine the starting position of each subsection."
/// With `/Index`'s counts that gives the stream's whole extent, which §7.3.8.2 then requires the
/// data to agree with — "[a]ll of these constraints shall be consistent". A stream carrying
/// fewer records than that is short whether a filter failed or a producer miscounted, and the
/// records it does carry are whole: each field's width comes from `/W` and each row's object
/// number from `/Index` and its position, so nothing in a row depends on a row after it.
///
/// What the pair pins is the *statement* that comes with the shortfall. Everywhere else in this
/// reader an object number with no entry has been deleted — §7.5.6's most recent copy, ADR 0100 —
/// and here it has not: the file meant to say something about it and the bytes are gone. **Since
/// ADR 0789 that difference reaches the answer as well as the count**: a number `/Index` declared
/// and the data did not describe is not a deletion, so §7.3.10's own header — the object's number
/// written beside its bytes — is the file's one surviving statement about it, and it is taken.
/// Nothing on this disk exercises the shortfall: the crawl's damaged cross-reference streams lose
/// no *stated* row, because a truncated `FlateDecode` usually loses only RFC 1951's final block.
#[test]
fn a_cross_reference_stream_shorter_than_its_own_index_says_what_it_lost() {
    let build = |carried: usize| {
        let (out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
        let mut bytes = out.into_bytes();
        let stream_at = bytes.len();
        let entries: [[u64; 3]; 6] = [
            [0, 0, 65535],
            [1, offset_of(offsets[0]), 0],
            [1, offset_of(offsets[1]), 0],
            [1, offset_of(offsets[2]), 0],
            [1, offset_of(offsets[3]), 0],
            [1, offset_of(stream_at), 0],
        ];
        // `/Index [0 6]` is written whatever `carried` is: the dictionary's claim is the
        // constant, and the data under it is what moves.
        let widths = [1usize, 4, 2];
        let mut data = Vec::new();
        for row in entries.iter().take(carried) {
            for (width, value) in widths.iter().zip(row) {
                let field = value.to_be_bytes();
                data.extend_from_slice(field.get(8 - width..).unwrap_or_default());
            }
        }
        bytes.extend_from_slice(
            format!(
                "5 0 obj\n<< /Type /XRef /Size 6 /Index [0 6] /W [1 4 2] /Root 1 0 R \
                 /Length {} >>\nstream\n",
                data.len()
            )
            .as_bytes(),
        );
        bytes.extend_from_slice(&data);
        bytes.extend_from_slice(b"\nendstream\nendobj\n");
        bytes.extend_from_slice(format!("startxref\n{stream_at}\n%%EOF\n").as_bytes());
        bytes
    };

    let whole = open(build(6));
    assert_eq!(
        whole.cross_reference_entries_lost(),
        0,
        "a stream as long as its own arithmetic loses nothing"
    );
    assert!(
        object(&whole, 4).as_string().is_some(),
        "and every object it names is reachable"
    );

    let short = open(build(4));
    assert_eq!(
        short.cross_reference_entries_lost(),
        2,
        "two of the six records /Index states are not in the data"
    );
    assert!(
        object(&short, 3).as_dict().is_some(),
        "the records the data carries are whole and are read"
    );
    assert_eq!(
        object(&short, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the original".to_vec()),
        "and the object whose record went missing is read from its own header, because a record \
         the data does not carry is not the deletion a type 0 record would have been"
    );
    assert_eq!(
        short.misfiled_objects(),
        vec![4],
        "which the reader says out loud, so the recovery is answerable"
    );
}

/// ISO 32000-2 §7.5.5: the trailer is read from the end of the file, and "the end" is not "the
/// last two kilobytes".
///
/// > PDF processors should read a PDF file from its end.
///
/// The pair differs in one thing: whether a second, truncated copy of the whole document follows
/// the first one's `%%EOF`. That copy carries objects and no cross-reference section of its own,
/// so the file's last `startxref` is the *first* copy's and it is a correct one — the file is
/// invalid under the sentence above, and its cross-reference information is neither damaged nor
/// missing. §C.4 permits a rebuild "[w]hen a PDF processor reads a PDF file with a damaged or
/// missing cross-reference table", which this is not, and a rebuild here answers with the
/// appended copy because a scan takes the body's order (see the first test in this file).
///
/// `open` asserts that the table rather than a scan is what was read, which is what fails on a
/// reader that gives up at the window. The corpus witness is
/// `format-corpus/jhove-errors/PDF-HUL-138/6.2017-0960.pdf`, a 21-page paper this reader showed
/// no page of at all; the copy below is padded past the window because that is the only thing
/// about the witness that matters (ADR 0379).
#[test]
fn a_trailer_further_back_than_the_window_is_still_the_files_trailer() {
    let build = |appended: bool| {
        let (mut out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
        classic_section(&mut out, &offsets[..4], "");
        if appended {
            let (copy, _) = body(&[
                SKELETON[0],
                SKELETON[1],
                SKELETON[2],
                // Long enough that the first copy's `startxref` is outside the tail the reader
                // looks at first, which is the witness's eight megabytes in miniature.
                &format!("4 0 obj\n({})\nendobj\n", "the appended copy ".repeat(256)),
            ]);
            out.push_str(&copy);
        }
        out.into_bytes()
    };

    let plain = open(build(false));
    assert_eq!(
        object(&plain, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the original".to_vec()),
        "with nothing appended the table is found at the end and read"
    );

    let with_a_copy = open(build(true));
    assert_eq!(
        object(&with_a_copy, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the original".to_vec()),
        "the appended copy states no cross-reference section, so the file's own last one still \
         decides what every object is"
    );
}

/// A document whose page tree is inside an object stream, with the table readable or not.
///
/// The two arms differ in one entry: `/XXXDecode` on the cross-reference stream, which is the
/// witness's own defect — `pdf-differences/UnknownFilter/UnknownFilter-Linearized.pdf` puts an
/// unimplementable filter on the cross-reference stream of a file whose objects are all intact.
/// Everything else, the object stream included, is byte for byte the same.
///
/// `spare_at_top_level` writes a second definition of object 4 *after* the object stream, which
/// is §7.5.7's freed-and-reused number: "that object number shall be reused only for an ordinary
/// (uncompressed) object other than an object stream".
fn packed_document(readable: bool, spare_at_top_level: bool, filter: &str) -> Vec<u8> {
    let pages = "<< /Type /Pages /Count 1 /Kids [4 0 R] >>";
    let page = "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 10 10] /Resources << >> >>";
    let header = format!("3 0 4 {} ", pages.len() + 1);
    let first = header.len();
    let data = format!("{header}{pages} {page}");

    let (out, offsets) = body(&[
        "1 0 obj\n<< /Type /Catalog /Pages 3 0 R >>\nendobj\n",
        &format!(
            "2 0 obj\n<< /Type /ObjStm /N 2 /First {first} {filter}/Length {} >>\nstream\n{data}\n\
             endstream\nendobj\n",
            data.len()
        ),
    ]);
    let mut bytes = out.into_bytes();
    let reused_at = bytes.len();
    if spare_at_top_level {
        bytes.extend_from_slice(b"4 0 obj\n(the reused number)\nendobj\n");
    }

    let stream_at = bytes.len();
    let entries: [[u64; 3]; 6] = [
        [0, 0, 65535],
        [1, offset_of(offsets[0]), 0],
        [1, offset_of(offsets[1]), 0],
        [2, 2, 0],
        // Object 4: a type 1 entry at the ordinary object where the file reuses the number, and
        // otherwise the object stream's second member.
        if spare_at_top_level {
            [1, offset_of(reused_at), 0]
        } else {
            [2, 2, 1]
        },
        [1, offset_of(stream_at), 0],
    ];
    let extra = if readable {
        "/Root 1 0 R "
    } else {
        "/Root 1 0 R /Filter /XXXDecode "
    };
    bytes.extend_from_slice(&xref_stream_object(5, Some(0), &entries, extra, [1, 4, 2]));
    bytes.extend_from_slice(format!("startxref\n{stream_at}\n%%EOF\n").as_bytes());
    bytes
}

/// Opens a document, insisting a scan is what produced its cross-reference information.
fn open_rebuilt(bytes: Vec<u8>) -> Document {
    let document = Document::open(bytes).expect("the fixture's objects are all intact");
    assert!(
        document.was_recovered(),
        "the table is unreadable and a scan must be what answered"
    );
    document
}

/// ISO 32000-2 §7.5.7 and §C.4: a rebuild reaches the objects an object stream holds.
///
/// §C.4 licenses the reconstruction and says what it scans:
///
/// > When a PDF processor reads a PDF file with a damaged or missing cross-reference table, it
/// > may attempt to rebuild the table by scanning all the objects in the file.
///
/// and §7.5.7 says where a file may put an object:
///
/// > An object stream is a stream object in which a sequence of indirect objects may be stored,
/// > as an alternative to their being stored at the outermost PDF file level.
///
/// So a scan for `N G obj` headers finds *some* of the objects in the file, and a modern file
/// packs everything but its streams where that scan cannot see. The recovery is stated by the
/// same clause rather than guessed:
///
/// > N pairs of integers separated by white-space, where the first integer in each pair shall
/// > represent the object number of a compressed object and the second integer shall represent
/// > the byte offset in the decoded stream of that object
///
/// The pair below is one document whose page tree and page are compressed, read once through its
/// own cross-reference stream and once through a rebuild. A reader that stops at the outermost
/// level opens the second and has no page tree at all — which is what the witness does.
#[test]
fn a_rebuild_enters_the_objects_an_object_stream_names() {
    let read = open(packed_document(true, false, ""));
    let rebuilt = open_rebuilt(packed_document(false, false, ""));

    for (document, how) in [(&read, "its own table"), (&rebuilt, "a rebuild")] {
        let catalog = document.catalog().expect("/Root");
        let pages = document
            .get_key(&catalog, "Pages")
            .as_dict()
            .cloned()
            .unwrap_or_else(|| {
                panic!("the page tree is inside the object stream, read through {how}")
            });
        assert_eq!(
            document.get_key(&pages, "Count").as_integer(),
            Some(1),
            "and its entries are the producer's own, read through {how}"
        );
        assert!(
            document
                .get_key(&pages, "Kids")
                .as_array()
                .and_then(|kids| kids.first().cloned())
                .map(|kid| document.resolve(&kid))
                .and_then(|kid| kid.as_dict().cloned())
                .is_some(),
            "as is the page it names, read through {how}"
        );
    }

    let recovered = rebuilt.compressed_objects_recovered();
    assert_eq!(
        (recovered.streams, recovered.read, recovered.objects),
        (1, 1, 2),
        "and the rebuild says what it recovered: one object stream, two objects"
    );
    assert!(recovered.is_whole(), "with nothing left unread");
    assert!(
        read.compressed_objects_recovered().is_empty(),
        "while a document read from its own table expands nothing at all — the recovery is the \
         one place in this reader that opens an object stream nobody has asked for"
    );
}

/// ISO 32000-2 §7.5.7: an ordinary object written after an object stream outranks its claim on
/// the number.
///
/// > If either an object stream or a compressed object is deleted and the object number is
/// > freed, that object number shall be reused only for an ordinary (uncompressed) object other
/// > than an object stream.
///
/// The fixture writes the reuse the clause describes — object 4 as a string after the object
/// stream that used to hold the page — and the entry the scan made must survive the recovery,
/// because the copy further into the file is the newer (§7.5.6, ADR 4018). The other order is
/// `reader_review_2326.rs`'s `a_rebuilt_update_reads_the_copy_further_into_the_file`.
#[test]
fn a_scanned_object_outranks_an_object_streams_claim_on_its_number() {
    let rebuilt = open_rebuilt(packed_document(false, true, ""));

    assert_eq!(
        object(&rebuilt, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the reused number".to_vec()),
        "the ordinary object is what the number names"
    );
    assert!(
        object(&rebuilt, 3).as_dict().is_some(),
        "and the compressed object whose number nothing else claims is still entered"
    );
    let recovered = rebuilt.compressed_objects_recovered();
    assert_eq!(
        (recovered.objects, recovered.already_at_top_level),
        (1, 1),
        "and the recovery says how many of its offers were declined, because the rule above is a \
         reading and a file that exercises it should be visible"
    );
}

/// A stream this reader cannot decode loses its objects loudly, §7.5.7 and trap 5.
///
/// The same document again, with the unimplementable filter moved from the cross-reference
/// stream onto the *object* stream: the rebuild finds the stream, cannot read what is inside it,
/// and must say so rather than reporting a recovery that reached everything. The witness is
/// `pdf-differences/UnknownFilter/UnknownFilter-objstm.pdf`, whose README calls the file
/// "effectively unprocessable as many objects are inaccessible".
#[test]
fn a_rebuild_that_cannot_read_an_object_stream_says_so() {
    let rebuilt = open_rebuilt(packed_document(false, false, "/Filter /XXXDecode "));

    let recovered = rebuilt.compressed_objects_recovered();
    assert_eq!(
        (recovered.streams, recovered.read, recovered.objects),
        (1, 0, 0),
        "the stream was found and nothing came out of it"
    );
    assert_eq!(
        recovered.unreadable, 1,
        "which is the count that keeps a partial recovery from reading like a whole one"
    );
    assert!(!recovered.is_whole());
    assert!(
        object(&rebuilt, 3).is_null(),
        "and what the stream held is missing rather than invented"
    );
}

/// One zlib stream holding `payload` in a single stored block, finished or not.
///
/// RFC 1951 section 3.2.3's BFINAL is the only difference between the two, which is what makes the
/// pair above a comparison rather than two files: the decoder receives every byte either way and
/// only one of them says the stream is over. §7.4.4.1 makes the format normative for `FlateDecode`,
/// and RFC 1950's Adler-32 is written only where the stream claims to be complete.
fn zlib_stored(payload: &[u8], complete: bool) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    out.push(u8::from(complete));
    let length = u16::try_from(payload.len()).expect("every fixture here is a few hundred bytes");
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(&(!length).to_le_bytes());
    out.extend_from_slice(payload);
    if complete {
        let (mut low, mut high) = (1u32, 0u32);
        for byte in payload {
            low = (low + u32::from(*byte)) % 65521;
            high = (high + low) % 65521;
        }
        out.extend_from_slice(&((high << 16) | low).to_be_bytes());
    }
    out
}

/// ISO 32000-2 §7.5.4: an entry this reader could not read is not §7.5.6's deletion.
///
/// A file states where an object is twice — §7.5.4's entry and §7.3.10's own header — and it
/// §7.5.4 states a third thing above both of them, in the subsection's header:
///
/// > The two integers denote (respectively) the object number of the first object in this
/// > subsection and the number of entries in the subsection.
///
/// So a subsection whose reading stops half way has still *mentioned* every number its header
/// covers. §7.5.4 gives exactly one way of saying an object number names nothing —
///
/// > There are two kinds of cross-reference entries: one for objects that are in use and another
/// > for objects that have been deleted and therefore are free.
///
/// — and that is an entry which was read. The pair below differs only in object 4's entry: in one
/// file its generation field is `000/0`, which does not lex as a number and takes the rest of the
/// subsection with it; in the other the entry is the `f` the clause defines. A reader that treats
/// both as *this number names nothing* loses the first file's object 4, and one that treats both
/// as *look for the header* undoes ADR 0100 and resurrects the second file's deleted object.
#[test]
fn an_entry_the_reader_cannot_read_is_not_a_deletion() {
    let build = |fourth: &dyn Fn(usize) -> String| -> Vec<u8> {
        let (mut out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
        let at = out.len();
        out.push_str("xref\n0 5\n0000000000 65535 f \n");
        for offset in offsets.iter().take(3) {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        out.push_str(&fourth(offsets[3]));
        let _ = write!(
            out,
            "trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        out.into_bytes()
    };

    let unreadable = open(build(&|offset| format!("{offset:010} 000/0 n \n")));
    assert_eq!(
        object(&unreadable, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the original".to_vec()),
        "an entry the reader could not read leaves the object's own header standing"
    );
    assert_eq!(
        unreadable.misfiled_objects(),
        vec![4],
        "and the repair is answerable rather than silent"
    );
    assert!(
        unreadable.catalog().is_ok(),
        "while the entries read before the damage are still the table's"
    );

    let deleted = open(build(&|_| String::from("0000000000 00000 f \n")));
    assert!(
        object(&deleted, 4).is_null(),
        "a free entry says the number names nothing, and no header may undo that"
    );
    assert!(
        deleted.misfiled_objects().is_empty(),
        "and nothing was repaired, because nothing was wrong"
    );
}

/// ISO 32000-2 §7.5.6: what each appended trailer states is its own, and the merge is not it.
///
/// > The added trailer shall contain all the entries except the Prev entry (if present) from the
/// > previous trailer, whether modified or not.
///
/// [`pdf_syntax::XrefTable::trailer`] answers what a *reader* wants — the merge, so that `/Root`
/// resolves whichever section stated it — and that answer cannot distinguish a file obeying the
/// sentence above from one that does not. `xref::sections` is the second answer, and this is the
/// comparison that shows they are different: the same document written twice, differing only in
/// whether the newest trailer restates `/ID`, is one document to the merge and two to this.
#[test]
fn each_cross_reference_section_reports_the_trailer_it_states_rather_than_the_merge() {
    let build = |restated: &str| {
        let (mut out, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
        let first_at = out.len();
        classic_section(&mut out, &offsets, "/ID [<AA> <BB>] ");
        let at = out.len();
        out.push_str("4 0 obj\n(the replacement)\nendobj\n");
        let second_at = out.len();
        out.push_str("xref\n");
        subsection(&mut out, 4, &[(at, 'n')]);
        let _ = write!(
            out,
            "trailer\n<< /Size 5 /Root 1 0 R {restated}/Prev {first_at} >>\n\
             startxref\n{second_at}\n%%EOF\n"
        );
        (out.into_bytes(), first_at, second_at)
    };

    for (restated, newest_states_id) in [("/ID [<AA> <CC>] ", true), ("", false)] {
        let (bytes, first_at, second_at) = build(restated);
        let document = open(bytes);
        assert!(
            document.trailer().get("ID").is_some(),
            "the merge carries the identifier from whichever section stated it, either way"
        );

        let sections = pdf_syntax::xref::sections(document.bytes(), document.limits());
        let offsets: Vec<usize> = sections.iter().map(|section| section.offset).collect();
        assert_eq!(
            offsets,
            vec![second_at, first_at],
            "startxref first, then what /Prev points back to"
        );
        assert!(
            sections.iter().all(|section| section.classic),
            "both sections are written as §7.5.4 tables"
        );
        assert_eq!(
            sections
                .first()
                .and_then(|section| section.trailer.get("ID"))
                .is_some(),
            newest_states_id,
            "and the newest section's own trailer says only what the file wrote in it"
        );
        assert!(
            sections
                .last()
                .and_then(|section| section.trailer.get("ID"))
                .is_some(),
            "while the section it points back to states its own"
        );
    }
}

/// A file written entirely with §7.5.8's streams states no `xref` keyword, and says so.
///
/// §7.5.8.1 forbids one outright — "the keywords xref and trailer shall no longer be used" — so a
/// caller judging what stands around that keyword has no subject in such a file, and needs to be
/// told rather than left to guess from the offset.
#[test]
fn a_cross_reference_stream_section_is_not_reported_as_a_classic_table() {
    let document = open(skeleton_with_xref_stream([1, 4, 2], true));
    let sections = pdf_syntax::xref::sections(document.bytes(), document.limits());
    assert_eq!(sections.len(), 1, "one section, and it is the stream");
    assert!(
        sections.iter().all(|section| !section.classic),
        "a cross-reference stream has no xref keyword"
    );
    assert!(
        sections
            .first()
            .is_some_and(|section| section.trailer.get("Root").is_some()),
        "§7.5.8.2 puts the trailer's entries in the stream's own dictionary"
    );
}

/// §7.5.2's header is the *earliest* of the two markers a file may carry, not the PDF one first.
///
/// §12.7.8.2.2 gives an FDF the header `%FDF-1.n` and §12.7.8.2.1 makes everything else about its
/// structure clause 7's — §7.5.2's rule that "the byte offsets shall be calculated from the
/// PERCENT SIGN of the header" included. A file can hold both markers, and this tree writes one:
/// Table 240 bit 14 embeds a whole PDF inside an FDF, so `%PDF-` turns up a few hundred bytes
/// into a file whose own header is at byte zero.
///
/// The pair is the calibration (trap 13): the same two markers, in the two orders. Whichever is
/// first is the header, and a reader ranking them by kind gets exactly one of these right.
#[test]
fn the_header_is_whichever_marker_stands_first_in_the_file() {
    let file = |header: &str, planted: &str| -> Vec<u8> {
        let padding = "x".repeat(200);
        let body = format!(
            "1 0 obj\n<< /Type /Catalog /Marker ({planted}{padding}) >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n"
        );
        let mut out = format!("{header}\n");
        let mut offsets = Vec::new();
        for object in body.split_inclusive("endobj\n") {
            offsets.push(out.len());
            out.push_str(object);
        }
        let table_at = out.len();
        let size = offsets.len() + 1;
        let _ = writeln!(out, "xref\n0 {size}");
        out.push_str("0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table_at}\n%%EOF\n"
        );
        out.into_bytes()
    };

    // An FDF carrying a PDF: `open` is what asserts the table was read rather than scanned, and
    // the catalog proves the offsets were measured from byte zero.
    let fdf = open(file("%FDF-1.2", "%PDF-1.7 "));
    assert!(
        fdf.catalog()
            .expect("the FDF's own object 1")
            .get("Marker")
            .is_some(),
        "measured from the %FDF- at byte zero"
    );

    // And the other order, which is the case that made the ranking-by-kind rule look right.
    let pdf = open(file("%PDF-1.7", "%FDF-1.2 "));
    assert!(
        pdf.catalog()
            .expect("the PDF's own object 1")
            .get("Marker")
            .is_some(),
        "measured from the %PDF- at byte zero"
    );
}

/// The HEAD-era rule five writers used: past the highest number the reader kept, or `/Size`.
fn past_the_kept_numbers(document: &Document) -> u32 {
    let kept = document.xref().object_numbers().max().unwrap_or_default();
    let size = document
        .trailer()
        .get("Size")
        .and_then(Object::as_integer)
        .and_then(|size| u32::try_from(size).ok())
        .unwrap_or_default();
    (kept + 1).max(size)
}

/// One section over the skeleton and object 4, whose last entry is `last` for object 5, under a
/// `/Size` of 5 that leaves object 5 out — the understatement ADR 2346 §2 counts in the corpus.
fn with_fifth_entry(last: &str, fifth: &str) -> Vec<u8> {
    let mut chunks: Vec<&str> = SKELETON.to_vec();
    chunks.push(SPARE);
    if !fifth.is_empty() {
        chunks.push(fifth);
    }
    let (mut out, offsets) = body(&chunks);
    let at = out.len();
    out.push_str("xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets.iter().take(4) {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "{last}\ntrailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// **A new object is numbered past every number a section stated, not past the numbers kept.**
///
/// §7.5.4's subsection header states "the number of entries in the subsection", so `0 6` states
/// object 5 whether its entry is in use, free, or will not lex. A writer numbering from the
/// in-use entries alone gives a new object number 5 in the last two files: one the file freed,
/// whose next use §7.5.4 says carries "the generation number to be used the next time an object
/// with that object number is created", and one whose object the reader still finds by its own
/// header. The intact file's answer is the old rule's, which is what keeps every writer's output
/// for such a file as it was (ADR 2362).
///
/// Calibrated per trap 13: `past_the_kept_numbers` is the rule the writers used, and it names 5
/// for both damaged files.
#[test]
fn the_next_object_number_is_past_every_number_a_section_states() {
    let intact = {
        let mut chunks: Vec<&str> = SKELETON.to_vec();
        chunks.push(SPARE);
        let (mut out, offsets) = body(&chunks);
        classic_section(&mut out, &offsets, "");
        open(out.into_bytes())
    };
    assert_eq!(intact.xref().past_every_stated_number(), 5);
    assert_eq!(past_the_kept_numbers(&intact), 5);

    let freed = open(with_fifth_entry("0000000000 00001 f ", ""));
    assert_eq!(freed.xref().highest_stated_number(), Some(5));
    assert_eq!(past_the_kept_numbers(&freed), 5, "the old rule reuses it");
    assert_eq!(freed.xref().past_every_stated_number(), 6);

    let unread = open(with_fifth_entry(
        "xxxxxxxxxx 00000 n ",
        "5 0 obj\n(found by its header)\nendobj\n",
    ));
    assert!(
        object(&unread, 5).as_string().is_some(),
        "the plant: object 5 resolves although its entry was not read"
    );
    assert_eq!(past_the_kept_numbers(&unread), 5, "the old rule reuses it");
    assert_eq!(unread.xref().past_every_stated_number(), 6);
}

/// **A table rebuilt by scanning keeps the numbers the table it replaced had stated.**
///
/// A table of free entries alone names no object, so it is rebuilt from the body's headers, and
/// the scan finds objects 1 to 4. The table's `0 10` still stands in the file and states objects
/// up to 9, so a conversion numbering a new object from the scan alone would take a number the
/// file's own section names.
#[test]
fn a_rebuilt_table_keeps_the_numbers_its_sections_stated() {
    let mut chunks: Vec<&str> = SKELETON.to_vec();
    chunks.push(SPARE);
    let (mut out, _) = body(&chunks);
    let at = out.len();
    out.push_str("xref\n0 10\n");
    for _ in 0..10 {
        out.push_str("0000000000 65535 f \n");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    let document = Document::open(out.into_bytes()).expect("the body's objects are intact");
    assert!(
        document.was_recovered(),
        "a table naming no object is rebuilt"
    );
    assert_eq!(past_the_kept_numbers(&document), 5);
    assert_eq!(document.xref().highest_stated_number(), Some(9));
    assert_eq!(document.xref().past_every_stated_number(), 10);
}

/// A body of four objects whose main section is written first, then a newer section for object 4.
///
/// The newer section's `/Prev` is the main section's offset plus `displacement`, and its
/// `/Size` is the text given, so a test can state a `/Prev` the bytes disprove (Annex F's
/// first-page trailer is the case: its `/Prev` is "the main cross-reference table", §F.3.11) and
/// a `/Size` the file does or does not state. The newer section holds the catalogue and object 4, so that the
/// section a reader *does* reach leads to a catalogue and has an entry of its own to find.
fn main_section_then_newer(displacement: i64, size: &str, newer: &[(usize, char)]) -> Vec<u8> {
    let mut chunks: Vec<&str> = SKELETON.to_vec();
    chunks.push(SPARE);
    let (mut out, offsets) = body(&chunks);
    let main_at = out.len();
    out.push_str("xref\n");
    let mut main = vec![(0, 'f')];
    main.extend(offsets.iter().take(3).map(|offset| (*offset, 'n')));
    subsection(&mut out, 0, &main);
    out.push_str("trailer\n<< /Size 4 >>\n");
    let newer_at = out.len();
    out.push_str("xref\n");
    let entries: Vec<(usize, char)> = newer
        .iter()
        .map(|&(field, kind)| (if kind == 'n' { offsets[3] } else { field }, kind))
        .collect();
    subsection(&mut out, 1, &[(offsets[0], 'n')]);
    subsection(&mut out, 4, &entries);
    let previous = i64::try_from(main_at).expect("a fixture offset") + displacement;
    let _ = write!(
        out,
        "trailer\n<< {size}/Root 1 0 R /Prev {previous} >>\nstartxref\n{newer_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// ISO 32000-2 Table 15 and §F.3.4: a `/Prev` the bytes disprove leaves `/Size`'s range unread.
///
/// > The Size value shall be the combined number of entries in both the first-page
/// > cross-reference table and the main cross-reference table.
///
/// The file below is the shape Annex F gives a linearized file — a newer section holding some
/// objects, a main section holding the rest, the newer trailer's `/Prev` naming the main one —
/// with a `/Prev` a few bytes into the main section, where no section begins. The catalogue
/// is in the newer section, and the page tree and the page below it are in the section
/// that was not reached: a reader that stops at the unreadable `/Prev` has a catalogue with no
/// page tree. Against it is the same file with the right offset.
#[test]
fn a_previous_section_that_does_not_read_leaves_the_numbers_below_size_to_their_own_headers() {
    let right = main_section_then_newer(0, "/Size 5 ", &[(0, 'n')]);
    let wrong = main_section_then_newer(3, "/Size 5 ", &[(0, 'n')]);

    for (name, bytes, cut) in [
        ("the right offset", right, false),
        ("a wrong offset", wrong, true),
    ] {
        let document = Document::open(bytes).expect("the fixture's objects are all intact");
        assert!(!document.was_recovered(), "{name}: the table was read");
        assert_eq!(
            document.cross_reference_chain_was_cut(),
            cut,
            "{name}: the report says whether the file's own /Prev led to a section"
        );
        let catalog = document
            .catalog()
            .expect("the catalogue is in the newest section");
        let pages = document.get_key(&catalog, "Pages");
        assert!(
            pages.as_dict().is_some(),
            "{name}: the page tree is reached"
        );
        assert!(
            object(&document, 3).as_dict().is_some(),
            "{name}: so is the page"
        );
        assert_eq!(
            object(&document, 4).as_string().map(<[u8]>::to_vec),
            Some(b"the original".to_vec()),
            "{name}: and the newer section's own entry"
        );
    }
}

/// A linearized file in Annex F's layout: the parameter dictionary, the first-page section
/// after it, the first page's objects, then the rest of the document and the main section near the
/// end. The first-page trailer's `/Prev` is the main section's offset plus `displacement`.
///
/// Object 4 is the parameter dictionary, 5 the catalogue and 6 the first page, all in the
/// first-page section; objects 1 (the page tree) and 2 (the second page) are in the main section,
/// which is why a reader that cannot follow `/Prev` has a catalogue with no page tree.
fn linearized_with_a_previous_off_by(displacement: i64) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let dictionary_at = out.len();
    out.push_str("4 0 obj\n<< /Linearized 1 /L 0 /N 2 /O 6 /E 0 /T 0 /H [0 0] >>\nendobj\n");
    let first_at = out.len();
    // The section's own text is written once with a placeholder `/Prev` of the width the real
    // one takes, so that the objects after it stand at the offsets the section states.
    let section_len = |previous: i64| {
        let mut probe = String::new();
        subsection(&mut probe, 4, &[(0, 'n'), (0, 'n'), (0, 'n')]);
        let _ = write!(
            probe,
            "trailer\n<< /Size 7 /Root 5 0 R /Prev {previous:010} >>\nstartxref\n0\n%%EOF\n"
        );
        "xref\n".len() + probe.len()
    };
    let objects_at = first_at + section_len(0);
    let chunks = [
        "5 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n",
        "6 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 10 10] /Resources << >> >>\nendobj\n",
        "1 0 obj\n<< /Type /Pages /Count 2 /Kids [6 0 R 2 0 R] >>\nendobj\n",
        "2 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 20 20] >>\nendobj\n",
    ];
    let mut at = objects_at;
    let mut offsets = Vec::new();
    for chunk in chunks {
        offsets.push(at);
        at += chunk.len();
    }
    let main_at = at;
    let previous = i64::try_from(main_at).expect("a fixture offset") + displacement;
    out.push_str("xref\n");
    subsection(
        &mut out,
        4,
        &[(dictionary_at, 'n'), (offsets[0], 'n'), (offsets[1], 'n')],
    );
    let _ = write!(
        out,
        "trailer\n<< /Size 7 /Root 5 0 R /Prev {previous:010} >>\nstartxref\n0\n%%EOF\n"
    );
    assert_eq!(out.len(), objects_at, "the first-page section's width");
    for chunk in chunks {
        out.push_str(chunk);
    }
    assert_eq!(out.len(), main_at);
    out.push_str("xref\n");
    subsection(
        &mut out,
        0,
        &[(0, 'f'), (offsets[2], 'n'), (offsets[3], 'n')],
    );
    out.push_str("trailer\n<< /Size 3 >>\n");
    let _ = write!(out, "startxref\n{first_at}\n%%EOF\n");
    out.into_bytes()
}

/// ISO 32000-2 §F.3.3 and §F.3.4: the pages of a linearized file are reached through the main
/// section even when the first-page trailer's `/Prev` is off by some bytes.
///
/// > The Size value shall be the combined number of entries in both the first-page
/// > cross-reference table and the main cross-reference table.
///
/// The first-page section holds the catalogue and the first page; the page tree and the second
/// page stand only in the main section, which the wrong `/Prev` does not reach. The page count
/// the reader walks to must be the one the linearization dictionary's `/N` states.
#[test]
fn the_pages_of_a_linearized_file_are_reached_through_a_main_section_its_previous_misses() {
    for (name, displacement, cut) in [
        ("the right offset", 0, false),
        ("a /Prev 7 bytes into the main table", 7, true),
        ("a /Prev 12 bytes before it", -12, true),
    ] {
        let document = Document::open(linearized_with_a_previous_off_by(displacement))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!document.was_recovered(), "{name}: the table was read");
        assert_eq!(document.cross_reference_chain_was_cut(), cut, "{name}");
        let catalog = document.catalog().expect("the first-page section holds it");
        let tree = document.get_key(&catalog, "Pages");
        let tree = tree
            .as_dict()
            .unwrap_or_else(|| panic!("{name}: no page tree"));
        let kids = document.get_key(tree, "Kids");
        assert_eq!(
            kids.as_array().map(<[Object]>::len),
            Some(2),
            "{name}: the two pages the linearization dictionary's /N states"
        );
        assert!(
            object(&document, 2).as_dict().is_some(),
            "{name}: the second page stands only in the main section"
        );
    }
}

/// §7.5.6: what the section that was read deletes stays deleted behind an unreadable `/Prev`.
///
/// > Deleted objects shall be left unchanged in the PDF file, but shall be marked as deleted by
/// > means of their cross-reference entries.
///
/// The rule used is that a number a section read describes — a free entry is a description —
/// is never asked for by its header. Object 4 is freed by the section
/// that is read, its body is still in the file, and it must stay absent.
#[test]
fn an_object_the_reached_section_frees_is_not_resurrected_behind_an_unreadable_previous() {
    let bytes = main_section_then_newer(3, "/Size 5 ", &[(0, 'f')]);
    let document = Document::open(bytes).expect("the fixture's objects are all intact");
    assert!(
        object(&document, 4).is_null(),
        "a deletion is the newest statement"
    );
    assert!(
        object(&document, 2).as_dict().is_some(),
        "an unmentioned number is read by header"
    );
}

/// A `/Size` the trailer does not state makes no range, so nothing is invented for it.
#[test]
fn a_previous_section_that_does_not_read_and_no_size_declares_nothing() {
    let bytes = main_section_then_newer(3, "", &[(0, 'n')]);
    let document = Document::open(bytes).expect("the catalogue is in the newest section");
    assert!(
        object(&document, 2).is_null(),
        "no range was stated, so none is read"
    );
}

/// A `/Size` of the largest integer states a range and allocates nothing for it.
#[test]
fn an_enormous_size_behind_an_unreadable_previous_is_one_range_not_one_entry_each() {
    let bytes = main_section_then_newer(3, "/Size 4294967295 ", &[(0, 'n')]);
    let document = Document::open(bytes).expect("the fixture's objects are all intact");
    assert!(object(&document, 2).as_dict().is_some());
    assert!(
        object(&document, 4_000_000_000).is_null(),
        "no header names it"
    );
    assert_eq!(document.xref().highest_stated_number(), Some(u32::MAX - 1));
}

/// A `/Prev` that is not an offset names a section no reader can find, and counts as unreached.
#[test]
fn a_previous_that_is_not_an_offset_is_an_unreachable_section_too() {
    let mut chunks: Vec<&str> = SKELETON.to_vec();
    chunks.push(SPARE);
    let (mut out, offsets) = body(&chunks);
    let at = out.len();
    out.push_str("xref\n");
    subsection(&mut out, 1, &[(offsets[0], 'n')]);
    let _ = write!(
        out,
        "trailer\n<< /Size 5 /Root 1 0 R /Prev (not an offset) >>\nstartxref\n{at}\n%%EOF\n"
    );
    let document = Document::open(out.into_bytes()).expect("the fixture's objects are intact");
    assert!(object(&document, 2).as_dict().is_some());
}

/// The file of [`a_previous_section_that_does_not_read_finds_a_compressed_object_by_its_stream`]:
/// the newest section holds the catalogue, the main section the object stream, and the object
/// stream holds the page tree (object 3) and the page (object 4).
///
/// `reuse_four` writes object 4 a second time at the outermost level, which §7.5.7 makes the live
/// copy of the number whatever an object stream also claims. `second_member` is the number the
/// object stream's header gives its second object, 4 unless a test states a number the trailer's
/// `/Size` of 5 does not reach.
fn compressed_behind_an_unreadable_previous(reuse_four: bool, second_member: u32) -> Vec<u8> {
    let pages = "<< /Type /Pages /Count 1 /Kids [4 0 R] >>";
    let page = "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 10 10] /Resources << >> >>";
    let header = format!("3 0 {second_member} {} ", pages.len() + 1);
    let data = format!("{header}{pages} {page}");
    let (mut out, offsets) = body(&[
        "1 0 obj\n<< /Type /Catalog /Pages 3 0 R >>\nendobj\n",
        &format!(
            "2 0 obj\n<< /Type /ObjStm /N 2 /First {} /Length {} >>\nstream\n{data}\n\
             endstream\nendobj\n",
            header.len(),
            data.len()
        ),
    ]);
    if reuse_four {
        out.push_str("4 0 obj\n(the reused number)\nendobj\n");
    }
    let main_at = out.len();
    out.push_str("xref\n");
    subsection(
        &mut out,
        0,
        &[(0, 'f'), (offsets[0], 'n'), (offsets[1], 'n')],
    );
    out.push_str("trailer\n<< /Size 5 >>\n");
    let newer_at = out.len();
    out.push_str("xref\n");
    subsection(&mut out, 1, &[(offsets[0], 'n')]);
    let _ = write!(
        out,
        "trailer\n<< /Size 5 /Root 1 0 R /Prev {} >>\nstartxref\n{newer_at}\n%%EOF\n",
        main_at + 3
    );
    out.into_bytes()
}

/// §7.5.7: behind a `/Prev` that reads no section, an object stream is found by its own header
/// and the objects that header names are entered, unless the file also writes the number at the
/// outermost level.
///
/// > If either an object stream or a compressed object is deleted and the object number is
/// > freed, that object number shall be reused only for an ordinary (uncompressed) object
/// > other than an object stream.
#[test]
fn a_previous_section_that_does_not_read_finds_a_compressed_object_by_its_stream() {
    let document = Document::open(compressed_behind_an_unreadable_previous(false, 4))
        .expect("the fixture's objects are all intact");
    assert!(document.cross_reference_chain_was_cut());
    assert!(
        object(&document, 3).as_dict().is_some(),
        "the page tree is a member of object stream 2"
    );
    assert!(
        object(&document, 4).as_dict().is_some(),
        "and so is the page"
    );
    assert!(document.compressed_objects_recovered().objects >= 2);

    let reused = Document::open(compressed_behind_an_unreadable_previous(true, 4))
        .expect("the fixture's objects are all intact");
    assert_eq!(
        object(&reused, 4).as_string().map(<[u8]>::to_vec),
        Some(b"the reused number".to_vec()),
        "an ordinary object outranks an object stream's claim on its number"
    );
    assert_eq!(
        reused.compressed_objects_recovered().already_at_top_level,
        1,
        "and the number it declined is counted"
    );
}

/// §7.5.7 and Table 15: a number the trailer's `/Size` does not reach is not the older sections'
/// to give, so an object stream's member beyond it is not entered.
///
/// The header below names object 9 as the second member while `/Size` is 5. Object 3, the
/// first member, is inside the range and is entered as before.
#[test]
fn a_member_of_an_older_object_stream_beyond_size_is_not_entered() {
    let document = Document::open(compressed_behind_an_unreadable_previous(false, 9))
        .expect("the fixture's objects are all intact");
    assert!(document.cross_reference_chain_was_cut());
    assert!(
        object(&document, 3).as_dict().is_some(),
        "the member inside /Size is entered"
    );
    assert!(
        object(&document, 9).as_dict().is_none(),
        "the member beyond /Size is not: no section describes a number the trailer does not state"
    );
}

#[test]
fn object_stream_member_order_need_not_match_object_number_order() {
    let catalog = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n";
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << >> /Marker (page-three) >>";
    let pages = "<< /Type /Pages /Kids [3 0 R] /Count 1 /Marker (pages-two) >>";
    let header = format!("3 0 2 {} ", page.len() + 1);
    let data = format!("{header}{page} {pages}");
    let first = header.len();
    let objstm = format!(
        "4 0 obj\n<< /Type /ObjStm /N 2 /First {first} /Length {} >>\nstream\n{data}\nendstream\nendobj\n",
        data.len()
    );
    let (body_bytes, offsets) = body(&[catalog, &objstm]);
    let mut bytes = body_bytes.into_bytes();
    let xref_at = bytes.len();
    let entries = [
        [0, 0, 65535],
        [1, offset_of(offsets[0]), 0],
        [2, 4, 1], // object 2 is second in the member sequence
        [2, 4, 0], // object 3 is first
        [1, offset_of(offsets[1]), 0],
        [1, offset_of(xref_at), 0], // object 5 self-entry
    ];
    bytes.extend_from_slice(&xref_stream_object(
        5,
        Some(0),
        &entries,
        "/Root 1 0 R ",
        [1, 4, 2],
    ));
    bytes.extend_from_slice(format!("startxref\n{xref_at}\n%%EOF\n").as_bytes());

    let document = open(bytes);
    let pages = object(&document, 2);
    let page = object(&document, 3);
    assert_eq!(
        pages
            .as_dict()
            .and_then(|d| d.get("Marker"))
            .and_then(Object::as_string),
        Some(&b"pages-two"[..])
    );
    assert_eq!(
        page.as_dict()
            .and_then(|d| d.get("Marker"))
            .and_then(Object::as_string),
        Some(&b"page-three"[..])
    );
}

#[test]
fn a_zero_width_type_field_defaults_a_valid_incremental_entry_to_type_one() {
    let (mut bytes, offsets) = body(&[SKELETON[0], SKELETON[1], SKELETON[2], SPARE]);
    let previous = bytes.len();
    classic_section(&mut bytes, &offsets, "");

    let mut bytes = bytes.into_bytes();
    let stream_at = bytes.len();
    let mut data = Vec::new(); // W [0 4 2]: no type byte, four-byte offset, two-byte generation.
    data.extend_from_slice(
        &u32::try_from(stream_at)
            .expect("small fixture")
            .to_be_bytes(),
    );
    data.extend_from_slice(&0u16.to_be_bytes());
    let dict = format!(
        "5 0 obj\n<< /Type /XRef /Size 6 /Index [5 1] /W [0 4 2] /Root 1 0 R /Prev {previous} /Length {} >>\nstream\n",
        data.len()
    );
    bytes.extend_from_slice(dict.as_bytes());
    bytes.extend_from_slice(&data);
    bytes.extend_from_slice(b"\nendstream\nendobj\n");
    bytes.extend_from_slice(format!("startxref\n{stream_at}\n%%EOF\n").as_bytes());

    let document = open(bytes);
    assert!(object(&document, 5).as_stream().is_some());
    assert!(document.catalog().is_ok());
}

/// ISO 32000-2 §7.5.7, EC3 #114 permits indirect uncompressed dictionary values.
/// `/N`, `/First` and `/Length` are ordinary integer objects outside the `ObjStm`.
/// The existing direct-value object-stream test supplies the complementary control.
#[test]
fn object_stream_dictionary_values_may_reference_uncompressed_objects() {
    let pages = "<< /Type /Pages /Count 1 /Kids [4 0 R] >>";
    let page = "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 10 10] /Resources << >> >>";
    // The title contains the stream terminator bytes *inside a literal string*. Reading
    // until the first textual endstream instead of resolving /Length loses this member.
    let info = "<< /Title (before\nendstream\nafter) >>";
    let header = format!(
        "3 0 4 {} 8 {} ",
        pages.len() + 1,
        pages.len() + page.len() + 2
    );
    let data = format!("{header}{pages} {page} {info}");

    let mut bytes = b"%PDF-2.0\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let catalog_at = bytes.len();
    bytes.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 3 0 R >>\nendobj\n");
    let stream_at = bytes.len();
    bytes.extend_from_slice(
        format!(
            "2 0 obj\n<< /Type /ObjStm /N 5 0 R /First 6 0 R /Length 7 0 R >>\nstream\n{data}\n\
             endstream\nendobj\n"
        )
        .as_bytes(),
    );
    let n_at = bytes.len();
    bytes.extend_from_slice(b"5 0 obj\n3\nendobj\n");
    let first_at = bytes.len();
    bytes.extend_from_slice(format!("6 0 obj\n{}\nendobj\n", header.len()).as_bytes());
    let length_at = bytes.len();
    bytes.extend_from_slice(format!("7 0 obj\n{}\nendobj\n", data.len()).as_bytes());

    let xref_at = bytes.len();
    let entries: [[u64; 3]; 10] = [
        [0, 0, 65535],
        [1, offset_of(catalog_at), 0],
        [1, offset_of(stream_at), 0],
        [2, 2, 0], // object 3 is member 0 of ObjStm 2
        [2, 2, 1], // object 4 is member 1 of ObjStm 2
        [1, offset_of(n_at), 0],
        [1, offset_of(first_at), 0],
        [1, offset_of(length_at), 0],
        [2, 2, 2], // object 8 is member 2 of ObjStm 2
        [1, offset_of(xref_at), 0],
    ];
    bytes.extend_from_slice(&xref_stream_object(
        9,
        Some(0),
        &entries,
        "/Root 1 0 R /Info 8 0 R ",
        [1, 4, 2],
    ));
    bytes.extend_from_slice(format!("startxref\n{xref_at}\n%%EOF\n").as_bytes());

    let document = open(bytes);
    assert!(
        !document.was_recovered(),
        "the exact xref stream remains authoritative"
    );
    let tree = document.get(ObjectId::new(3, 0));
    let tree = tree
        .as_dict()
        .expect("/N and /First references locate member 3");
    assert_eq!(
        tree.get("Type")
            .and_then(Object::as_name)
            .map(pdf_syntax::Name::as_bytes),
        Some(&b"Pages"[..])
    );
    assert_eq!(tree.get("Count").and_then(Object::as_integer), Some(1));
    let page = document.get(ObjectId::new(4, 0));
    let page = page
        .as_dict()
        .expect("the second compressed member is a page");
    assert_eq!(
        page.get("Type")
            .and_then(Object::as_name)
            .map(pdf_syntax::Name::as_bytes),
        Some(&b"Page"[..])
    );
    assert_eq!(
        page.get("Parent").and_then(Object::as_reference),
        Some(ObjectId::new(3, 0))
    );
    let info = document.get(ObjectId::new(8, 0));
    assert_eq!(
        info.as_dict()
            .and_then(|d| d.get("Title"))
            .and_then(Object::as_string),
        Some(&b"before\nendstream\nafter"[..]),
        "indirect /Length includes the entire literal string rather than stopping at its embedded marker"
    );
}

/// **An explicit entry in an intact current section is missing once its number passes `/Size`** —
/// ISO 32000-2 §7.5.5, Table 15's `/Size` row:
///
/// > Any object in a cross-reference section whose number is greater than this value shall be
/// > ignored and defined to be missing by a PDF reader.
///
/// The same file twice: under `/Size 6` object 5 is read; under `/Size 4` its entry is ignored, so
/// object 5 is §7.3.10's missing object, the null object, while object 4, whose number is not
/// *greater* than the value, is still read, and the table still names its catalogue, so nothing is
/// rebuilt (ADR 5933, `doc/questions/A2196`).
#[test]
fn an_explicit_current_entry_past_size_is_missing() {
    let (mut out, offsets) = body(&[
        SKELETON[0],
        SKELETON[1],
        SKELETON[2],
        SPARE,
        "5 0 obj\n(the high object)\nendobj\n",
    ]);
    classic_section(&mut out, &offsets, "");
    assert!(out.contains("/Size 6 "));
    let within = open(out.as_bytes().to_vec());
    assert_eq!(
        object(&within, 5).as_string().map(<[u8]>::to_vec),
        Some(b"the high object".to_vec()),
        "object 5 is not greater than /Size 6"
    );
    let past = open(out.replace("/Size 6 ", "/Size 4 ").into_bytes());
    assert!(!past.was_recovered(), "the table still names its catalogue");
    assert_eq!(
        object(&past, 5),
        Object::Null,
        "object 5 is greater than /Size 4"
    );
    assert_eq!(past.xref().ignored_past_size(), Some(5));
    assert_eq!(within.xref().ignored_past_size(), None);
    assert!(
        object(&past, 4).as_string().is_some(),
        "object 4 is not greater than /Size 4"
    );
}

/// A string that holds what looks like a header is read whole by the rebuild scan (ADR 5605).
///
/// Each candidate is read up to the next one first, and `(see 2 0 obj)` puts a candidate inside
/// object 1's value; the read that reaches that candidate is read again over a wider stretch, so
/// object 1 is still found — and `2 0 obj)`, which is no object, is not.
#[test]
fn the_rebuild_scan_reads_an_object_past_a_header_inside_its_string() {
    let table = pdf_syntax::xref::scan_for_objects(
        b"1 0 obj\n(see 2 0 obj) endobj\n",
        pdf_syntax::Limits::default(),
    );
    assert_eq!(table.location(1), Some(pdf_syntax::Location::Offset(0)));
    assert_eq!(table.location(2), None);
}

/// One classic section over the skeleton, the spare and `extra` (objects 5 and 6), every entry in
/// use, under a trailer whose `/Size` is `size` and whose `/Root` is `root`.
fn under_size(size: u32, root: u32, extra: &[&str]) -> Vec<u8> {
    let mut chunks: Vec<&str> = SKELETON.to_vec();
    chunks.push(SPARE);
    chunks.extend_from_slice(extra);
    let (mut out, offsets) = body(&chunks);
    let at = out.len();
    out.push_str("xref\n");
    let mut entries = vec![(0, 'f')];
    entries.extend(offsets.iter().map(|offset| (*offset, 'n')));
    subsection(&mut out, 0, &entries);
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root {root} 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// **An entry numbered past its section's `/Size` is ignored and its object is missing** — ISO
/// 32000-2 §7.5.5, Table 15's `/Size` row: "Any object in a cross-reference section whose number
/// is greater than this value shall be ignored and defined to be missing by a PDF reader". `/Size
/// 5` and an entry for object 6 that locates a string: object 6 is §7.3.10's missing object, the
/// null object, while object 5, whose number is not *greater* than the value, is read. The number
/// stays stated, so no writer gives it to a new object (ADR 5933).
#[test]
fn an_entry_numbered_past_size_is_ignored() {
    let document = open(under_size(
        5,
        1,
        &[
            "5 0 obj\n(at the value)\nendobj\n",
            "6 0 obj\n(past the value)\nendobj\n",
        ],
    ));
    assert!(!document.was_recovered(), "the table names its catalogue");
    assert!(
        object(&document, 5).as_string().is_some(),
        "object 5 is not greater than /Size 5"
    );
    assert_eq!(object(&document, 6), Object::Null, "object 6 is missing");
    assert!(!document.xref().object_numbers().any(|number| number == 6));
    assert_eq!(document.xref().highest_stated_number(), Some(6));
    assert_eq!(document.xref().past_every_stated_number(), 7);
    assert_eq!(document.xref().ignored_past_size(), Some(6));
}

/// **A table the rule leaves with no catalogue is damaged, and §C.4's rebuild reads the file.**
/// The trailer's `/Root` names object 6 under `/Size 5`, so what the section leaves names no
/// catalogue, which is a damaged table as one that never named it is: the rebuild finds object 6
/// by its own header, and the document opens (ADR 5933).
#[test]
fn a_catalogue_numbered_past_size_is_found_by_the_rebuild() {
    let catalogue = "6 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n";
    let document = Document::open(under_size(5, 6, &["5 0 obj\n(spare)\nendobj\n", catalogue]))
        .expect("the rebuild finds the catalogue");
    assert!(document.was_recovered(), "the table is rebuilt");
    assert!(object(&document, 6).as_dict().is_some());
    assert_eq!(
        document.xref().ignored_past_size(),
        Some(6),
        "the rebuilt table still names what the section's own reading ignored"
    );
}

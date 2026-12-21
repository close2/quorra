//! Review 2326's findings against the file reader, each as the hand-built file that shows it.
//!
//! Trap 8 is why these are built rather than found: no document on this disk carries an
//! uncompressed PDF attachment that reuses its host's object numbers *and* has a broken
//! `startxref`, and none points one object stream's entry at another. Each test below builds the
//! one shape the finding names and asserts what ISO 32000-2 clause 7.5 says a reader sees.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that does not open should fail loudly, and every fixture here \
              is a few hundred bytes, so no offset or object number can overflow"
)]

use std::collections::BTreeMap;

use pdf_syntax::repair::{self, RepairClass};
use pdf_syntax::{Document, Object, ObjectId};

/// A file assembled in order, remembering where each object's header stands.
#[derive(Default)]
struct File {
    bytes: Vec<u8>,
    at: BTreeMap<u32, usize>,
}

impl File {
    fn new() -> Self {
        let mut file = Self::default();
        file.push("%PDF-1.7\n%\u{80}\u{81}\u{82}\u{83}\n");
        file
    }

    fn push(&mut self, text: &str) {
        self.bytes.extend_from_slice(text.as_bytes());
    }

    fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Writes `number 0 obj value endobj`.
    fn object(&mut self, number: u32, value: &str) {
        self.at.insert(number, self.len());
        self.push(&format!("{number} 0 obj\n{value}\nendobj\n"));
    }

    /// Writes a stream object whose dictionary is `dict` plus `/Length`, stated as `length`.
    fn stream(&mut self, number: u32, dict: &str, length: &str, data: &[u8]) {
        self.at.insert(number, self.len());
        self.push(&format!(
            "{number} 0 obj\n<< {dict} /Length {length} >>\nstream\n"
        ));
        self.bytes.extend_from_slice(data);
        self.push("\nendstream\nendobj\n");
    }

    /// Writes §7.5.7's object stream holding one member, `member` as `value`.
    fn object_stream(&mut self, number: u32, member: u32, value: &str, n: &str) {
        let header = format!("{member} 0 ");
        let data = format!("{header}{value}");
        self.stream(
            number,
            &format!("/Type /ObjStm /N {n} /First {}", header.len()),
            &data.len().to_string(),
            data.as_bytes(),
        );
    }

    fn offset(&self, number: u32) -> u64 {
        u64::try_from(self.at[&number]).expect("a few hundred bytes")
    }

    /// Writes §7.5.8's cross-reference stream as `number`, its records `[type, field 2, field 3]`
    /// for the numbers from 0 up, at `/W [1 4 2]`, and `startxref` naming it.
    fn xref_stream(&mut self, number: u32, records: &[[u64; 3]], extra: &str) {
        let size = records.len();
        self.xref_stream_sized(number, records, size, extra);
    }

    /// [`Self::xref_stream`] with `/Size` stated as `size`, for a stream whose `/Index` numbers
    /// its records other than from 0 up.
    fn xref_stream_sized(&mut self, number: u32, records: &[[u64; 3]], size: usize, extra: &str) {
        let mut data = Vec::new();
        for record in records {
            for (width, value) in [1_usize, 4, 2].into_iter().zip(record) {
                data.extend_from_slice(&value.to_be_bytes()[8 - width..]);
            }
        }
        let at = self.len();
        self.stream(
            number,
            &format!("/Type /XRef /Size {size} /W [1 4 2] {extra}"),
            &data.len().to_string(),
            &data,
        );
        self.push(&format!("startxref\n{at}\n%%EOF\n"));
    }
}

fn object(document: &Document, number: u32) -> Object {
    document.get(ObjectId {
        number,
        generation: 0,
    })
}

fn logged(document: &Document, class: &RepairClass) -> bool {
    document
        .repair_classes()
        .iter()
        .any(|logged| logged.name == class.name)
}

fn marker(document: &Document) -> Option<Vec<u8>> {
    let catalog = document.catalog().expect("/Root names a dictionary");
    document
        .get_key(&catalog, "Marker")
        .as_string()
        .map(<[u8]>::to_vec)
}

/// A complete PDF whose objects 1, 2 and 5 reuse the host's numbers, with a stream of its own
/// in front of them, so that an `endstream` search from the attachment's first byte ends inside
/// the attachment rather than at its end.
fn embedded_pdf() -> Vec<u8> {
    let mut inner = File::new();
    inner.stream(3, "", "5", b"hello");
    inner.object(1, "<< /Type /Catalog /Pages 2 0 R /Marker (inner) >>");
    inner.object(2, "<< /Type /Pages /Kids [] /Count 7 >>");
    inner.object(
        5,
        "<< /Type /Catalog /Pages 2 0 R /Marker (inner trailer) >>",
    );
    inner.push("trailer\n<< /Size 6 /Root 5 0 R >>\n%%EOF\n");
    inner.bytes
}

/// The host: its catalog and page tree, then the attachment as object 9, then — where `classic` —
/// a `trailer`, and otherwise a cross-reference stream's dictionary as the only trailer. The
/// `startxref` names no section, so the file is read by a rebuild.
fn host_with_attachment(indirect_length: bool, classic: bool) -> Vec<u8> {
    let inner = embedded_pdf();
    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R /Marker (host) >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    let length = if indirect_length {
        "10 0 R".to_owned()
    } else {
        inner.len().to_string()
    };
    file.stream(9, "/Type /EmbeddedFile", &length, &inner);
    file.object(10, &inner.len().to_string());
    if classic {
        file.push("trailer\n<< /Size 11 /Root 1 0 R >>\n");
    } else {
        file.stream(
            11,
            "/Type /XRef /Size 12 /W [1 1 1] /Root 1 0 R",
            "3",
            &[0, 0, 0],
        );
    }
    file.push("startxref\n999999\n%%EOF\n");
    file.bytes
}

/// ISO 32000-2 §C.4 licenses a rebuild "by scanning all the objects in the file", and §7.3.8.1
/// says what a stream's data is:
///
/// > A stream shall consist of a dictionary followed by zero or more bytes bracketed between the
/// > keywords stream (followed by newline) and endstream
///
/// so an `N G obj` inside an attachment's data is the attachment's bytes, not an object of the
/// file. Review 2326 F01: a scan that parses every candidate let the attachment's catalog, page
/// tree and trailer replace the host's. Each of the four shapes — a direct and an indirect
/// `/Length`, a classic trailer and a cross-reference stream's — must read the host.
#[test]
fn a_rebuild_does_not_take_objects_from_inside_a_stream() {
    for indirect_length in [false, true] {
        for classic in [true, false] {
            let document = Document::open(host_with_attachment(indirect_length, classic))
                .expect("the host's objects are intact");
            assert!(document.was_recovered(), "the startxref names nothing");
            assert_eq!(
                marker(&document),
                Some(b"host".to_vec()),
                "the catalog is the host's (indirect /Length {indirect_length}, classic \
                 trailer {classic})"
            );
            let pages = object(&document, 2);
            assert_eq!(
                pages
                    .as_dict()
                    .and_then(|pages| pages.get("Count"))
                    .and_then(Object::as_integer),
                Some(0),
                "and so is the page tree (indirect /Length {indirect_length}, classic trailer \
                 {classic})"
            );
            assert!(
                object(&document, 3).is_null(),
                "the attachment's own stream is no object of the host"
            );
        }
    }
}

/// Three revisions, the middle one's trailer unreadable: `missing` drops the `trailer` keyword,
/// otherwise it is followed by a string rather than a dictionary. The page tree and page are
/// written only in revision 1; revision 3 rewrites the catalog.
fn three_revisions(missing: bool) -> Vec<u8> {
    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R /Revision 1 >>");
    file.object(2, "<< /Type /Pages /Count 1 /Kids [3 0 R] >>");
    file.object(
        3,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << >> >>",
    );
    let first = file.len();
    file.push("xref\n0 4\n0000000000 65535 f \n");
    for number in 1..=3 {
        file.push(&format!("{:010} 00000 n \n", file.offset(number)));
    }
    file.push(&format!(
        "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{first}\n%%EOF\n"
    ));

    file.object(4, "(revision two)");
    let second = file.len();
    file.push(&format!(
        "xref\n0 1\n0000000000 65535 f \n4 1\n{:010} 00000 n \n",
        file.offset(4)
    ));
    if missing {
        file.push(&format!("<< /Size 5 /Root 1 0 R /Prev {first} >>\n"));
    } else {
        file.push("trailer\n(not a dictionary)\n");
    }
    file.push(&format!("startxref\n{second}\n%%EOF\n"));

    file.object(1, "<< /Type /Catalog /Pages 2 0 R /Revision 3 >>");
    let third = file.len();
    file.push(&format!(
        "xref\n0 2\n0000000000 65535 f \n{:010} 00000 n \n",
        file.offset(1)
    ));
    file.push(&format!(
        "trailer\n<< /Size 5 /Root 1 0 R /Prev {second} >>\nstartxref\n{third}\n%%EOF\n"
    ));
    file.bytes
}

/// ISO 32000-2 §7.5.5 puts each section's trailer after it and §7.5.6 chains the sections by
/// the trailer's `/Prev`, so a section whose trailer cannot be read leaves the older sections
/// named by nothing this reader can follow — not absent. Review 2326 F03: the walk ended as
/// though the chain were complete, and the page objects only revision 1 wrote read as null. The
/// break is ADR 2526's cut chain, recorded as `XREF_CHAIN_CUT`, and the numbers below `/Size`
/// that no read section described are found by their own headers.
#[test]
fn a_section_without_its_trailer_does_not_hide_the_older_sections() {
    for missing in [true, false] {
        let document = Document::open(three_revisions(missing)).expect("revision 3 reads");
        let catalog = document.catalog().expect("/Root");
        assert_eq!(
            document.get_key(&catalog, "Revision").as_integer(),
            Some(3),
            "the newest catalog is revision 3's (keyword missing {missing})"
        );
        assert_eq!(
            object(&document, 3)
                .as_dict()
                .and_then(|page| page.get("Type"))
                .and_then(Object::as_name)
                .map(|name| name.as_bytes().to_vec()),
            Some(b"Page".to_vec()),
            "the page revision 1 wrote is found (keyword missing {missing})"
        );
        assert!(
            object(&document, 2).as_dict().is_some(),
            "and its page tree (keyword missing {missing})"
        );
        assert!(
            logged(&document, &repair::XREF_CHAIN_CUT),
            "and the break is said (keyword missing {missing})"
        );
    }
}

/// How object stream 15 is written for one of review 2326's F04 and F05 cases.
#[derive(Clone, Copy, Debug)]
enum Fifteen {
    /// Its entry holds object stream 16's offset.
    EntryNamesSixteen,
    /// Its entry is itself a type 2 entry, inside object stream 16.
    InsideSixteen,
    /// Its entry is free, so it has no location.
    NoLocation,
    /// The object at its entry is a dictionary, not a stream.
    NotAStream,
    /// Its `/N` is past the entry budget.
    CountPastBudget,
}

/// Object 12 is compressed in object stream 15; object stream 16 holds another object 12.
fn compressed_twelve(fifteen: Fifteen) -> Vec<u8> {
    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    match fifteen {
        Fifteen::NotAStream => file.object(15, "<< /Type /ObjStm /N 1 /First 5 >>"),
        Fifteen::CountPastBudget => file.object_stream(15, 12, "(fifteen)", "99999999999"),
        _ => file.object_stream(15, 12, "(fifteen)", "1"),
    }
    file.object_stream(16, 12, "(sixteen)", "1");
    let mut records = vec![[0, 0, 0]; 18];
    records[0] = [0, 0, 65535];
    records[1] = [1, file.offset(1), 0];
    records[2] = [1, file.offset(2), 0];
    records[12] = [2, 15, 0];
    records[15] = match fifteen {
        Fifteen::EntryNamesSixteen => [1, file.offset(16), 0],
        Fifteen::InsideSixteen => [2, 16, 0],
        Fifteen::NoLocation => [0, 0, 0],
        Fifteen::NotAStream | Fifteen::CountPastBudget => [1, file.offset(15), 0],
    };
    records[16] = [1, file.offset(16), 0];
    records[17] = [1, u64::try_from(file.len()).expect("small"), 0];
    file.xref_stream(17, &records, "/Root 1 0 R");
    file.bytes
}

/// ISO 32000-2 §7.5.8.3's type 2 entry gives "\[t]he object number of the object stream in
/// which this object is stored", and §7.3.10 identifies an object by its own header — so the
/// object at an object stream's offset is that stream only where its header says so. Review 2326
/// F04: the object there was used whatever it was, and object 12 read stream 16's copy under
/// stream 15's entry. The disproved offset is repaired as an ordinary object's is, by the stream's
/// own header, and logged as `XREF_OFFSET_SEARCHED`.
#[test]
fn an_object_stream_entry_that_names_another_stream_is_not_followed() {
    let document =
        Document::open(compressed_twelve(Fifteen::EntryNamesSixteen)).expect("the table reads");
    assert!(!document.was_recovered(), "the table itself reads");
    assert_eq!(
        object(&document, 12).as_string().map(<[u8]>::to_vec),
        Some(b"fifteen".to_vec()),
        "object 12 is stream 15's member, found by stream 15's own header"
    );
    assert!(
        logged(&document, &repair::XREF_OFFSET_SEARCHED),
        "and the disproved offset is said"
    );
}

/// ISO 32000-2 §7.5.7: "\[t]he following objects shall not be stored in an object stream: Stream
/// objects", and Table 16 makes an object stream a stream with `/N` "\[t]he number of indirect
/// objects stored in the stream". Review 2326 F05: where object stream 15 cannot be opened —
/// itself compressed, located nowhere, not a stream, or with an `/N` past the entry budget — its
/// member reads as §7.3.10's null, and that loss of an object the file located is a repair to
/// say, not a silence.
#[test]
fn a_compressed_object_whose_object_stream_cannot_be_opened_is_a_repair() {
    for fifteen in [
        Fifteen::InsideSixteen,
        Fifteen::NoLocation,
        Fifteen::NotAStream,
        Fifteen::CountPastBudget,
    ] {
        let document = Document::open(compressed_twelve(fifteen)).expect("the table reads");
        assert!(
            object(&document, 12).is_null(),
            "object 12 has no readable stream ({fifteen:?})"
        );
        assert!(
            logged(&document, &repair::OBJECT_STREAM_UNREADABLE),
            "and its loss is said ({fifteen:?})"
        );
    }
}

/// The two orders of an object written once at the outermost level and once in an object
/// stream, in two revisions, with a `startxref` that names nothing.
///
/// `compressed_later`: revision 1 writes `5 0 obj (old)`, revision 2 an object stream holding 5
/// as `(new)`. Otherwise revision 1's object stream holds 5 as `(old)` and revision 2 writes the
/// ordinary `5 0 obj (new)`, the reuse §7.5.7 describes.
fn two_copies_of_five(compressed_later: bool) -> Vec<u8> {
    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    if compressed_later {
        file.object(5, "(old)");
    } else {
        file.object_stream(20, 5, "(old)", "1");
    }
    file.push("trailer\n<< /Size 21 /Root 1 0 R >>\nstartxref\n999999\n%%EOF\n");
    if compressed_later {
        file.object_stream(20, 5, "(new)", "1");
    } else {
        file.object(5, "(new)");
    }
    file.push("trailer\n<< /Size 21 /Root 1 0 R >>\nstartxref\n999999\n%%EOF\n");
    file.bytes
}

/// ISO 32000-2 §7.5.6: "the most recent copy of each object shall be the one accessed from the
/// PDF file", and an update is appended, so in a rebuilt table the copy further into the file is
/// the newer whether it is ordinary or compressed. Review 2326 F08: an ordinary copy beat every
/// compressed one whatever their positions, which read revision 1's object under an update that
/// compressed its replacement. §7.5.7's reuse of a freed number for an ordinary object is the
/// other order, and position reads it the same as before.
#[test]
fn a_rebuilt_update_reads_the_copy_further_into_the_file() {
    for compressed_later in [true, false] {
        let document =
            Document::open(two_copies_of_five(compressed_later)).expect("the objects read");
        assert!(document.was_recovered(), "the startxref names nothing");
        assert_eq!(
            object(&document, 5).as_string().map(<[u8]>::to_vec),
            Some(b"new".to_vec()),
            "revision 2's copy is read (compressed later {compressed_later})"
        );
    }
}

/// Where a repair of `class` was logged at a file offset, each such offset.
fn logged_offsets(document: &Document, class: &RepairClass) -> Vec<usize> {
    document
        .repairs()
        .iter()
        .filter(|repair| repair.class.name == class.name)
        .filter_map(|repair| match repair.at {
            repair::Site::Offset(offset) => Some(offset),
            _ => None,
        })
        .collect()
}

/// A catalog and an empty page tree, then the one cross-reference stream as object 3, whose
/// `/Length` states `shortfall` bytes fewer than its data holds.
fn stream_section_short_by(shortfall: usize) -> (Vec<u8>, usize) {
    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    let at = file.len();
    let records = [
        [0, 0, 65535],
        [1, file.offset(1), 0],
        [1, file.offset(2), 0],
        [1, u64::try_from(at).expect("a few hundred bytes"), 0],
    ];
    let mut data = Vec::new();
    for record in &records {
        for (width, value) in [1_usize, 4, 2].into_iter().zip(record) {
            data.extend_from_slice(&value.to_be_bytes()[8 - width..]);
        }
    }
    file.stream(
        3,
        "/Type /XRef /Size 4 /W [1 4 2] /Root 1 0 R",
        &(data.len() - shortfall).to_string(),
        &data,
    );
    file.push(&format!("startxref\n{at}\n%%EOF\n"));
    (file.bytes, at)
}

/// ISO 32000-2 §7.3.8.2 has a stream's `/Length` state "the number of bytes from the beginning of
/// the line following the keyword stream to the last byte just before the keyword endstream", and
/// §7.5.8.2 makes a cross-reference stream an ordinary stream in that respect. Review 2326 F02: the
/// stream was read to its `endstream`, and the parser's record of that was dropped, so the one
/// section of this file read as though it were well formed. The repair is logged at the file
/// offset of the stream's object, which is where the section is.
#[test]
fn a_cross_reference_stream_with_a_wrong_length_is_a_repair() {
    let (bytes, at) = stream_section_short_by(10);
    let document = Document::open(bytes).expect("the stream is read to its endstream");
    assert!(
        object(&document, 1).as_dict().is_some(),
        "the section was read, not rebuilt"
    );
    assert!(!logged(&document, &repair::XREF_REBUILT));
    let offsets = logged_offsets(&document, &repair::STREAM_EXTENT_FROM_ENDSTREAM);
    assert!(
        offsets.iter().any(|&offset| offset >= at),
        "the stream extent is a repair at a file offset in the section, not before {at}: {offsets:?}"
    );

    let (bytes, _) = stream_section_short_by(0);
    let document = Document::open(bytes).expect("a well-formed stream section");
    assert!(
        !logged(&document, &repair::STREAM_EXTENT_FROM_ENDSTREAM),
        "and a stream whose /Length is right is no repair"
    );
}

/// A classic section whose trailer writes `/Root` twice, the first naming the catalog; and, where
/// `findable` is false, a `startxref` that names no section, so the trailer is found by a scan.
fn classic_with_root_twice(findable: bool) -> (Vec<u8>, usize) {
    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    let xref = file.len();
    file.push("xref\n0 3\n0000000000 65535 f \n");
    for number in 1..=2 {
        file.push(&format!("{:010} 00000 n \n", file.offset(number)));
    }
    let trailer = file.len();
    let named = if findable { xref } else { xref + 1 };
    file.push(&format!(
        "trailer\n<< /Size 3 /Root 1 0 R /Root 2 0 R >>\nstartxref\n{named}\n%%EOF\n"
    ));
    (file.bytes, trailer)
}

/// ISO 32000-2 §7.3.7: "[m]ultiple entries in the same dictionary shall not have the same key".
/// A trailer is §7.5.5's dictionary, and Table 15's `/Root` there decides which catalog the reader
/// opens, so a second `/Root` read without a word decided which document was shown in silence.
/// Review 2326 F02: the parser that read the trailer of a classic section, and the one that read a
/// trailer a rebuild found by scanning, each kept a record nobody read. The repair is logged at a
/// file offset inside the trailer, and the first `/Root` is the one read.
#[test]
fn a_classic_trailer_with_root_twice_is_a_repair() {
    for findable in [true, false] {
        let (bytes, trailer) = classic_with_root_twice(findable);
        let document = Document::open(bytes).expect("the trailer is read");
        assert_eq!(
            logged(&document, &repair::XREF_REBUILT),
            !findable,
            "the section is read where startxref names it (findable {findable})"
        );
        assert_eq!(
            document.trailer().get("Root"),
            Some(&Object::Reference(ObjectId {
                number: 1,
                generation: 0
            })),
            "the first /Root is read (findable {findable})"
        );
        let offsets = logged_offsets(&document, &repair::DUPLICATE_KEY);
        assert!(
            offsets.iter().any(|&offset| offset > trailer),
            "the repeated key is a repair at a file offset in the trailer, past {trailer} \
             (findable {findable}): {offsets:?}"
        );
    }
}

fn reference(number: u32) -> Object {
    Object::Reference(ObjectId {
        number,
        generation: 0,
    })
}

/// A catalog (1), an empty page tree (2) and object 10, `(ten)`; the cross-reference stream (11)
/// states `index`'s pairs over `records`, which the caller orders to match.
fn indexed_stream(index: &str, records: impl Fn(&File) -> Vec<[u64; 3]>) -> Document {
    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    file.object(10, "(ten)");
    let records = records(&file);
    file.xref_stream_sized(11, &records, 12, &format!("/Root 1 0 R /Index [{index}]"));
    Document::open(file.bytes).expect("the stream is read")
}

/// Table 17: `/W`'s sum "can be used with the Index array to determine the starting position of
/// each subsection", so a pair whose first number is no object number still occupies its
/// records. Review 2326 F06: the pair was skipped without advancing past them, and every later
/// subsection was read from the skipped one's records.
#[test]
fn an_index_pair_that_names_no_object_still_occupies_its_records() {
    let document = indexed_stream("-1 2 0 3 10 1", |file| {
        vec![
            // The two records `-1 2` states, which no object number reaches.
            [1, file.offset(2), 0],
            [1, file.offset(10), 0],
            [0, 0, 65535],
            [1, file.offset(1), 0],
            [1, file.offset(2), 0],
            [1, file.offset(10), 0],
        ]
    });
    assert_eq!(
        object(&document, 10),
        Object::String(b"ten".to_vec().into())
    );
    assert!(
        document
            .catalog()
            .is_ok_and(|catalog| catalog.get("Pages").is_some()),
        "object 1 is read from its own record"
    );
    assert!(
        !logged(&document, &repair::XREF_REBUILT),
        "the stream is read as it stands"
    );
    assert!(
        !logged(&document, &repair::XREF_OFFSET_SEARCHED),
        "every offset is its object's"
    );
    assert!(
        logged(&document, &repair::XREF_STREAM_FIELDS),
        "the pair is a repair"
    );
}

/// §7.5.4: "A given object number shall not have an entry in more than one subsection within a
/// single section", and Table 17 says the same of `/Index`. Review 2326 F07: two entries for one
/// number were resolved without a word. The first in-use entry is read and the departure is
/// `XREF_ENTRY_DUPLICATED`, in a stream and in a classic table alike.
#[test]
fn two_entries_for_one_number_in_a_section_are_a_repair() {
    let streamed = indexed_stream("0 3 2 1 10 1", |file| {
        vec![
            [0, 0, 65535],
            [1, file.offset(1), 0],
            [1, file.offset(2), 0],
            [1, file.offset(10), 0],
            [1, file.offset(10), 0],
        ]
    });
    assert!(
        object(&streamed, 2).as_dict().is_some(),
        "the first entry for 2 is read"
    );
    assert!(logged(&streamed, &repair::XREF_ENTRY_DUPLICATED));
    assert!(
        !logged(&streamed, &repair::XREF_STREAM_FIELDS),
        "the pairs are in order"
    );

    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    file.object(3, "(three)");
    let xref = file.len();
    file.push(&format!(
        "xref\n0 4\n0000000000 65535 f \n{:010} 00000 n \n{:010} 00000 n \n{:010} 00000 n \n\
         3 1\n{:010} 00000 n \n",
        file.offset(1),
        file.offset(2),
        file.offset(3),
        file.offset(2),
    ));
    file.push(&format!(
        "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    ));
    let classic = Document::open(file.bytes).expect("the table is read");
    assert_eq!(
        object(&classic, 3),
        Object::String(b"three".to_vec().into())
    );
    assert!(logged(&classic, &repair::XREF_ENTRY_DUPLICATED));

    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    let xref = file.len();
    file.push(&format!(
        "xref\n0 1\n0000000000 65535 f \n2 1\n{:010} 00000 n \n1 1\n{:010} 00000 n \n",
        file.offset(2),
        file.offset(1),
    ));
    file.push(&format!(
        "trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    ));
    let disjoint = Document::open(file.bytes).expect("the table is read");
    assert!(
        !logged(&disjoint, &repair::XREF_ENTRY_DUPLICATED),
        "subsections out of order are not duplicates; §7.5.4 orders none"
    );
}

/// A classic first revision whose trailer names `/Info 7 0 R`, then an update written as a
/// cross-reference stream naming `/Info 12 0 R`, and a `startxref` that names no section.
fn classic_then_stream_update() -> Vec<u8> {
    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    file.object(7, "<< /Title (original) >>");
    let xref = file.len();
    file.push("xref\n0 3\n0000000000 65535 f \n");
    for number in 1..=2 {
        file.push(&format!("{:010} 00000 n \n", file.offset(number)));
    }
    file.push(&format!(
        "trailer\n<< /Size 13 /Root 1 0 R /Info 7 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    ));
    file.object(12, "<< /Title (update) >>");
    let records = vec![[0, 0, 65535], [1, file.offset(12), 0]];
    file.xref_stream_sized(
        14,
        &records,
        15,
        &format!("/Root 1 0 R /Info 12 0 R /Prev {xref} /Index [0 1 12 1]"),
    );
    // `startxref` names a byte inside the stream's data, which is no section.
    let broken = file.bytes.len() - b"\n%%EOF\n".len();
    let at = file.bytes[..broken]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .expect("the startxref line");
    file.bytes.truncate(at + 1);
    file.push("1\n%%EOF\n");
    file.bytes
}

/// §7.5.6 appends each update, so the trailer furthest into the file is the newest whichever kind
/// of section states it. Review 2326 F09: a rebuild asked the cross-reference streams only where
/// the last `trailer` keyword named no `/Root`, so a table whose updates are streams was rebuilt
/// with its original revision's trailer.
#[test]
fn a_rebuild_takes_the_newest_trailer_of_either_kind() {
    let document = Document::open(classic_then_stream_update()).expect("the file is rebuilt");
    assert!(logged(&document, &repair::XREF_REBUILT));
    assert_eq!(document.trailer().get("Info"), Some(&reference(12)));
}

/// Two classic revisions; the newer trailer leaves out `/Info` where `drop_info`.
fn update_without_info(drop_info: bool) -> Vec<u8> {
    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    file.object(3, "<< /Title (first) >>");
    let first = file.len();
    file.push("xref\n0 4\n0000000000 65535 f \n");
    for number in 1..=3 {
        file.push(&format!("{:010} 00000 n \n", file.offset(number)));
    }
    file.push(&format!(
        "trailer\n<< /Size 4 /Root 1 0 R /Info 3 0 R >>\nstartxref\n{first}\n%%EOF\n"
    ));
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 /Updated true >>");
    let second = file.len();
    file.push(&format!(
        "xref\n0 1\n0000000000 65535 f \n2 1\n{:010} 00000 n \n",
        file.offset(2)
    ));
    let info = if drop_info { "" } else { "/Info 3 0 R " };
    file.push(&format!(
        "trailer\n<< /Size 4 /Root 1 0 R {info}/Prev {first} >>\nstartxref\n{second}\n%%EOF\n"
    ));
    file.bytes
}

/// §7.5.6: "The added trailer shall contain all the entries except the Prev entry (if present)
/// from the previous trailer, whether modified or not." Review 2326 F10: an entry an update left
/// out was taken from the older trailer without a word. It still is taken, and the departure is
/// `TRAILER_ENTRY_INHERITED`; an update that restates it is no repair.
#[test]
fn a_trailer_entry_an_update_left_out_is_a_repair() {
    for drop_info in [true, false] {
        let document = Document::open(update_without_info(drop_info)).expect("both revisions read");
        assert_eq!(
            document.trailer().get("Info"),
            Some(&reference(3)),
            "{drop_info}"
        );
        assert_eq!(
            logged(&document, &repair::TRAILER_ENTRY_INHERITED),
            drop_info,
            "dropped {drop_info}"
        );
    }
}

/// §7.5.8.4: a hybrid-reference file's `/XRefStm` stream is a second place the same section
/// states entries, and its dictionary describes that stream. Review 2326 F10: the revision walk
/// laid the stream's dictionary over the table's trailer, so `/W` and `/Type /XRef` became the
/// revision's trailer entries.
#[test]
fn a_hybrid_streams_own_keys_are_not_its_revisions_trailer() {
    let mut file = File::new();
    file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
    file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    file.object(4, "(compressed elsewhere)");
    let records: Vec<u8> = [1_u64, file.offset(4), 0]
        .into_iter()
        .zip([1_usize, 4, 2])
        .flat_map(|(value, width)| value.to_be_bytes()[8 - width..].to_vec())
        .collect();
    let stream_at = file.len();
    file.stream(
        5,
        "/Type /XRef /Size 6 /W [1 4 2] /Index [4 1]",
        &records.len().to_string(),
        &records,
    );
    let xref = file.len();
    file.push(&format!(
        "xref\n0 3\n0000000000 65535 f \n{:010} 00000 n \n{:010} 00000 n \n",
        file.offset(1),
        file.offset(2)
    ));
    file.push(&format!(
        "trailer\n<< /Size 6 /Root 1 0 R /XRefStm {stream_at} >>\nstartxref\n{xref}\n%%EOF\n"
    ));
    let document = Document::open(file.bytes).expect("the hybrid file reads");
    assert_eq!(
        object(&document, 4),
        Object::String(b"compressed elsewhere".to_vec().into())
    );
    let mut trailers = Vec::new();
    document.each_revision(|revision| trailers.push(revision.trailer().clone()));
    assert_eq!(trailers.len(), 1);
    for key in ["W", "Index", "Type", "Length"] {
        assert!(trailers[0].get(key).is_none(), "{key} is the stream's own");
    }
    assert_eq!(trailers[0].get("Root"), Some(&reference(1)));
}

/// §7.5.2's NOTE 1 allows "arbitrary bytes preceding the %PDF-", and `read` looks for a header
/// past its window (ADR 2960). Review 2326 F12: the revision walk and the section listing counted
/// offsets from byte zero, so a file with more than a kilobyte of junk before its header opened
/// and then stated no revisions.
#[test]
fn the_revision_walk_counts_from_the_header_the_open_used() {
    let mut bytes = vec![b'#'; 2000];
    bytes.extend(update_without_info(false));
    let document = Document::open(bytes).expect("the far header is the origin");
    assert!(
        !logged(&document, &repair::XREF_REBUILT),
        "the stated chain is read"
    );
    let mut revisions = 0;
    document.each_revision(|_| revisions += 1);
    assert_eq!(revisions, 2, "both revisions are walked");
    assert_eq!(
        pdf_syntax::xref::sections(document.bytes(), document.limits()).len(),
        2,
        "and both sections listed"
    );
}

/// §7.5.7: "An object in an object stream shall not consist solely of an object reference";
/// §7.3.10's NOTE allows the chain only outside one. Review 2326 F14: such a member was followed
/// without a word. It is still followed, and it is `OBJECT_STREAM_MEMBER_A_REFERENCE`.
#[test]
fn a_compressed_member_that_is_only_a_reference_is_a_repair() {
    for value in ["3 0 R", "(direct)"] {
        let mut file = File::new();
        file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
        file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
        file.object(3, "(three)");
        file.object_stream(15, 12, value, "1");
        let records = vec![
            [0, 0, 65535],
            [1, file.offset(1), 0],
            [1, file.offset(2), 0],
            [1, file.offset(3), 0],
            [0, 0, 0],
            [0, 0, 0],
            [0, 0, 0],
            [0, 0, 0],
            [0, 0, 0],
            [0, 0, 0],
            [0, 0, 0],
            [0, 0, 0],
            [2, 15, 0],
            [0, 0, 0],
            [0, 0, 0],
            [1, file.offset(15), 0],
        ];
        file.xref_stream(16, &records, "/Root 1 0 R");
        let document = Document::open(file.bytes).expect("the file reads");
        let member = document.resolve(&reference(12));
        let bare = value.ends_with('R');
        let expected: &[u8] = if bare { b"three" } else { b"direct" };
        assert_eq!(member, Object::String(expected.to_vec().into()), "{value}");
        assert_eq!(
            logged(&document, &repair::OBJECT_STREAM_MEMBER_A_REFERENCE),
            bare,
            "{value}"
        );
    }
}

/// Table 19 places `/XRefStm` in a hybrid-reference file's trailer, a classic table's. Review
/// 2326 F15: a cross-reference stream's dictionary naming one was followed without a word. It
/// still is, and the departure is `XREF_STREAM_HYBRID_POINTER`.
#[test]
fn an_xrefstm_on_a_cross_reference_stream_is_a_repair() {
    for named in [true, false] {
        let mut file = File::new();
        file.object(1, "<< /Type /Catalog /Pages 2 0 R >>");
        file.object(2, "<< /Type /Pages /Kids [] /Count 0 >>");
        let records = vec![
            [0, 0, 65535],
            [1, file.offset(1), 0],
            [1, file.offset(2), 0],
        ];
        let extra = if named {
            format!("/Root 1 0 R /XRefStm {}", file.offset(1))
        } else {
            "/Root 1 0 R".to_owned()
        };
        file.xref_stream(3, &records, &extra);
        let document = Document::open(file.bytes).expect("the file reads");
        assert!(document.catalog().is_ok());
        assert_eq!(
            logged(&document, &repair::XREF_STREAM_HYBRID_POINTER),
            named,
            "named {named}"
        );
    }
}

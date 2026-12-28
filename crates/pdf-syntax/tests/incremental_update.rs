//! ISO 32000-2 §7.5.6's incremental update, written and then read back.
//!
//! # Why the reader is the test
//!
//! An update is bytes appended to a file, and the only statement worth making about it is that a
//! *reader* finds what it says. This tree has one — the same one 974 corpus documents go
//! through — so every test here writes an update, opens the result from scratch, and asks the
//! reader what the document now says.
//!
//! That is stronger than comparing the bytes with an expected string, and it is stronger in the
//! way that matters: it fails if the offsets are wrong, if the `/Prev` chain is broken, if the
//! subsection headers do not match the entries, or if the object was written in a syntax the
//! lexer does not accept. None of those is visible in a diff.
//!
//! # What it also asserts, every time
//!
//! **The original bytes are still there, unchanged.** §7.5.6's whole point is that changes are
//! appended "leaving its original contents intact", and a file this program has saved must still
//! contain whatever was signed, archived or notarised in it.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing, and its offsets are small sums of its own lengths"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::write::{UpdateError, incremental_update, incremental_update_freeing};
use pdf_syntax::{Document, Limits, Version};

/// A small document with a classic §7.5.4 cross-reference table.
fn classic() -> Vec<u8> {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Marked (no) >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n"
        .to_owned();

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The same document with a §7.5.8 cross-reference *stream* instead of a table.
///
/// Uncompressed, with Table 18's three fields at the widths `/W` states — which is what this
/// tree's own writer produces, so a file it writes is a file it can chain onto.
fn with_cross_reference_stream() -> Vec<u8> {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Marked (no) >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n"
        .to_owned();

    let mut out = Vec::from(&b"%PDF-1.7\n"[..]);
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.extend_from_slice(object.as_bytes());
    }
    let xref_at = out.len();

    // Object 0 is free, 1..=4 are the objects above, and 5 is the stream itself.
    let mut data = vec![0, 0, 0, 0, 0, 255, 255];
    for offset in &offsets {
        data.push(1);
        data.extend_from_slice(&u32::try_from(*offset).unwrap().to_be_bytes());
        data.extend_from_slice(&0_u16.to_be_bytes());
    }
    data.push(1);
    data.extend_from_slice(&u32::try_from(xref_at).unwrap().to_be_bytes());
    data.extend_from_slice(&0_u16.to_be_bytes());

    let mut header = String::new();
    let _ = write!(
        header,
        "5 0 obj\n<< /Type /XRef /Size 6 /W [1 4 2] /Root 1 0 R /ID [<0102> <0304>] /Length {} >>\nstream\n",
        data.len()
    );
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(&data);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    let mut tail = String::new();
    let _ = write!(tail, "startxref\n{xref_at}\n%%EOF\n");
    out.extend_from_slice(tail.as_bytes());
    out
}

/// One replacement: the catalog, with `/Marked` changed.
fn marked(document: &Document, value: &str) -> BTreeMap<ObjectId, Object> {
    let mut catalog = document.catalog().expect("the fixture states a /Root");
    catalog.insert(
        Name::new(&b"Marked"[..]),
        Object::String(value.as_bytes().to_vec().into()),
    );
    let mut replacements = BTreeMap::new();
    replacements.insert(root_id(document), Object::Dictionary(catalog));
    replacements
}

/// Which object the trailer's `/Root` names.
///
/// Taken from the document rather than written as a constant, because the fixtures here are
/// one hand-built file and six real ones and only the first has its catalog at object 1. A
/// constant would silently replace whatever *else* object 1 happens to be — in `bug900822.pdf`
/// that is the encryption dictionary, and the file it produced was one no reader could open.
fn root_id(document: &Document) -> ObjectId {
    document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .expect("every fixture names its catalog indirectly")
}

/// What the catalog's `/Marked` now says.
fn read_back(bytes: &[u8]) -> String {
    let document = Document::open(bytes.to_vec()).expect("the update is readable");
    let catalog = document.catalog().expect("a /Root");
    let value = document.get_key(&catalog, "Marked");
    let Object::String(bytes) = value else {
        panic!("/Marked is a string: {value:?}");
    };
    String::from_utf8(bytes.to_vec()).expect("the fixture writes ASCII")
}

#[test]
fn an_update_replaces_an_object_and_keeps_the_file_under_it() {
    let original = classic();
    let document = Document::open(original.clone()).unwrap();
    assert_eq!(read_back(&original), "no");

    let updated = incremental_update(&document, &marked(&document, "yes")).unwrap();
    assert!(
        updated.starts_with(&original),
        "§7.5.6 appends, 'leaving its original contents intact'"
    );
    assert_eq!(read_back(&updated), "yes");
}

/// §7.3.3 writes a real as "one or more decimal digits with an optional sign and a leading,
/// trailing, or embedded PERIOD", which no infinity and no NaN is: a replacement holding one, at
/// any depth, is refused by name rather than written as a number nobody stated (ADR 6925).
#[test]
fn an_update_holding_a_real_section_7_3_3_cannot_spell_is_refused() {
    let document = Document::open(classic()).unwrap();
    for value in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let mut catalog = document.catalog().expect("the fixture states a /Root");
        catalog.insert(
            Name::new(&b"Scale"[..]),
            Object::Array(vec![Object::Integer(1), Object::Real(value)].into()),
        );
        let mut replacements = BTreeMap::new();
        replacements.insert(root_id(&document), Object::Dictionary(catalog));
        let refused = incremental_update(&document, &replacements)
            .expect_err("§7.3.3 has no spelling for the value");
        assert_eq!(
            refused,
            UpdateError::NonFinite(pdf_syntax::write::NonFinite { value }),
            "{value}"
        );
    }
}

#[test]
fn an_update_chains_onto_an_update() {
    // §7.5.6's `/Prev` is a chain rather than a pair, and a second save has to find the first.
    let document = Document::open(classic()).unwrap();
    let once = incremental_update(&document, &marked(&document, "yes")).unwrap();

    let reopened = Document::open(once.clone()).unwrap();
    let twice = incremental_update(&reopened, &marked(&reopened, "again")).unwrap();
    assert!(twice.starts_with(&once));
    assert_eq!(read_back(&twice), "again");

    // And the objects the *first* update did not touch are still reachable through both links.
    let document = Document::open(twice).unwrap();
    let catalog = document.catalog().unwrap();
    let pages = document.get_key(&catalog, "Pages");
    assert!(matches!(pages, Object::Dictionary(_)), "{pages:?}");
}

/// ISO 32000-2 §7.5.2: an update counts its offsets from the header, wherever the header stands.
///
/// > The PDF file begins with the 5 characters "%PDF-" and byte offsets shall be calculated from
/// > the PERCENT SIGN (25h).
///
/// > NOTE 1 This provision allows for arbitrary bytes preceding the %PDF- without impacting the
/// > viability of the PDF file and its byte offsets.
///
/// Junk in front of the header must not make a saved file unsaveable: each update is read back
/// through its own cross-reference section rather than rebuilt by scanning, and the second save
/// chains onto the first, in both forms of section this writer appends.
#[test]
fn a_file_with_bytes_before_its_header_is_saved_twice_and_read_back_each_time() {
    for (form, fixture) in [
        ("table", classic()),
        ("stream", with_cross_reference_stream()),
    ] {
        let mut original = b"junk a mail gateway added\r\n".to_vec();
        original.extend_from_slice(&fixture);
        let document = Document::open(original.clone()).unwrap();
        assert!(!document.was_recovered(), "{form}: control, the original");
        assert_eq!(
            document.offset_origin(),
            27,
            "{form}: the header's position"
        );

        let once = incremental_update(&document, &marked(&document, "yes")).unwrap();
        assert!(
            once.starts_with(&original),
            "{form}: the first save appends"
        );
        let reopened = Document::open(once.clone()).unwrap();
        assert!(
            !reopened.was_recovered(),
            "{form}: the first save is read through its section"
        );
        assert_eq!(read_back(&once), "yes", "{form}");

        let twice = incremental_update(&reopened, &marked(&reopened, "again"))
            .expect("a file saved once can be saved again");
        assert!(twice.starts_with(&once), "{form}: the second save appends");
        let reopened = Document::open(twice.clone()).unwrap();
        assert!(
            !reopened.was_recovered(),
            "{form}: the second save is read through its section"
        );
        assert_eq!(read_back(&twice), "again", "{form}");
    }
}

/// §7.5.6's version rule, over a chain of cross-reference *streams* this writer appended.
///
/// The clause's sentence is one this collection of errata amended (Issue #399): the catalog of
/// an incremental update shall not reduce the version of the document, by its `/Version`'s value
/// or by its absence. It has a writer's consequence and a reader's, and this holds both at once
/// over three revisions of one file.
///
/// The writer's: an update is the only way an append can state a version at all, because
/// §7.5.2's header is in the bytes this writer may not touch — "leaving its original contents
/// intact" — and a later update must not undo it. The reader's: the document's version is the
/// latest any revision reached, so the third revision below, whose catalog carries no
/// `/Version`, leaves the file at the 2.0 the second one gave it.
#[test]
fn an_update_states_a_version_and_a_later_one_does_not_take_it_away() {
    // The fixtures state 1.7 in their headers, and the point of the entry is a version the
    // header does not state. One digit, and every offset in the file is where it was.
    let mut original = with_cross_reference_stream();
    let header = original
        .windows(8)
        .position(|window| window == b"%PDF-1.7")
        .expect("the fixture states a header");
    original[header.saturating_add(7)] = b'4';

    let document = Document::open(original.clone()).unwrap();
    assert_eq!(document.version(), Some(Version { major: 1, minor: 4 }));

    let mut catalog = document.catalog().unwrap();
    catalog.insert(
        Name::new(&b"Version"[..]),
        Object::Name(Name::new(&b"2.0"[..])),
    );
    let mut upgrade = BTreeMap::new();
    upgrade.insert(root_id(&document), Object::Dictionary(catalog));
    let upgraded = incremental_update(&document, &upgrade).unwrap();
    assert!(upgraded.starts_with(&original));

    let document = Document::open(upgraded.clone()).unwrap();
    assert_eq!(
        document.version(),
        Some(Version { major: 2, minor: 0 }),
        "an update upgrades the version the header states"
    );

    // A third revision rewrites the catalog and drops the entry — which is not what this tree's
    // own catalog rewrites do, since each builds its replacement out of the document's own
    // catalog, but it is what the clause's "or absence" is about.
    let mut stripped = document.catalog().unwrap();
    stripped.remove("Version");
    stripped.insert(
        Name::new(&b"Marked"[..]),
        Object::String(b"yes".to_vec().into()),
    );
    let mut third = BTreeMap::new();
    third.insert(root_id(&document), Object::Dictionary(stripped));
    let again = incremental_update(&document, &third).unwrap();
    assert!(again.starts_with(&upgraded));
    assert_eq!(read_back(&again), "yes");

    let document = Document::open(again).unwrap();
    assert_eq!(
        document.version(),
        Some(Version { major: 2, minor: 0 }),
        "the catalog of an incremental update reduces the version by neither value nor absence"
    );
}

#[test]
fn the_cross_reference_section_is_the_kind_the_file_already_uses() {
    // Nothing in the standard requires them to match, and a file whose sections are all one kind
    // is a file whose next reader has one thing to do.
    let table = Document::open(classic()).unwrap();
    let updated = incremental_update(&table, &marked(&table, "yes")).unwrap();
    let appended = &updated[classic().len()..];
    assert!(
        appended.windows(5).any(|window| window == b"xref\n"),
        "a table after a table"
    );

    let stream = Document::open(with_cross_reference_stream()).unwrap();
    let updated = incremental_update(&stream, &marked(&stream, "yes")).unwrap();
    let appended = &updated[with_cross_reference_stream().len()..];
    assert!(
        appended.windows(5).any(|window| window == b"/XRef"),
        "a stream after a stream"
    );
    assert_eq!(read_back(&updated), "yes");
}

/// §7.5.6: "[d]eleted objects shall be left unchanged in the PDF file, but shall be marked as
/// deleted by means of their cross-reference entries." The reader finds the object gone and the
/// bytes still there, in both forms of section. How the entry joins §7.5.4's free list is
/// [`a_freed_object_joins_the_free_list_under_its_next_generation`]'s subject.
#[test]
fn a_freed_object_is_gone_to_the_reader_and_still_in_the_file() {
    for (name, source) in [
        ("table", classic()),
        ("stream", with_cross_reference_stream()),
    ] {
        let document = Document::open(source.clone()).unwrap();
        let contents = ObjectId {
            number: 4,
            generation: 0,
        };
        assert!(
            document.xref().location(contents.number).is_some(),
            "{name}"
        );
        // The page lets go of its contents, and the contents object is freed with it.
        let page_id = ObjectId {
            number: 3,
            generation: 0,
        };
        let mut page = document.get(page_id).as_dict().cloned().unwrap();
        page.remove("Contents");
        let mut replacements = BTreeMap::new();
        replacements.insert(page_id, Object::Dictionary(page));
        let updated = incremental_update_freeing(&document, &replacements, &[contents]).unwrap();
        assert_eq!(&updated[..source.len()], &source[..], "{name}");

        let reopened = Document::open(updated.clone()).unwrap();
        assert!(
            reopened.xref().location(contents.number).is_none(),
            "{name}: the newest section says object 4 names nothing"
        );
        assert!(
            reopened.get(contents).is_null(),
            "{name}: and the reader answers null for it"
        );
        assert!(
            !reopened.was_recovered(),
            "{name}: a free entry is not a defect the reader repairs"
        );
        assert!(
            updated.windows(7).any(|w| w == b"4 0 obj"),
            "{name}: the object's bytes are still in the file"
        );
    }
}

#[test]
fn the_file_identifier_keeps_its_first_element_and_changes_its_second() {
    // §14.4: "The first byte string shall be a permanent identifier based on the contents of the
    // file at the time it was originally created … The second byte string shall be a changing
    // identifier based on the file's contents at the time it was last updated."
    let document = Document::open(classic()).unwrap();
    let updated = incremental_update(&document, &marked(&document, "yes")).unwrap();
    let reopened = Document::open(updated.clone()).unwrap();

    let id = reopened.trailer().get("ID").cloned().expect("an /ID");
    let Object::Array(parts) = id else {
        panic!("/ID is an array: {id:?}");
    };
    assert_eq!(parts.len(), 2);
    assert_eq!(
        parts[0],
        Object::String(vec![1, 2].into()),
        "the permanent half is the one the file was created with"
    );
    assert_ne!(parts[1], Object::String(vec![3, 4].into()));

    // And saving the same edit twice produces the same bytes: rule 3 says this crate has no
    // clock, and a changing identifier derived from the file's contents needs none.
    let again = incremental_update(&document, &marked(&document, "yes")).unwrap();
    assert_eq!(updated, again);
}

#[test]
fn a_document_that_cannot_be_chained_onto_is_refused_by_name() {
    // A refusal of the same shape as every other refusal in this tree: named rather than
    // written wrong.
    let broken = classic()
        .windows(9)
        .rposition(|window| window == b"startxref")
        .map(|at| classic()[..at].to_vec())
        .unwrap();
    let document = Document::open(broken).unwrap();
    assert!(document.was_recovered(), "the fixture is broken enough");
    assert_eq!(
        incremental_update(&document, &BTreeMap::new()),
        Err(UpdateError::Recovered)
    );
}

/// The offset the last `startxref` of `bytes` states, and that of the last `/Prev`.
fn stated(bytes: &[u8], key: &str) -> usize {
    let text = String::from_utf8_lossy(bytes);
    let (_, after) = text.rsplit_once(key).expect("the key is there");
    let digits: String = after
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().expect("an offset follows it")
}

/// Three kilobytes after `%%EOF` put §7.5.5's `startxref` out of the end of the file and leave it
/// what the document is opened by (ADR 0379), so §7.5.6's update chains to the section it names
/// (ADR 10035). Under a table and under a cross-reference stream.
#[test]
fn a_file_with_bytes_after_its_end_is_updated_from_the_section_it_was_opened_by() {
    for whole in [classic(), with_cross_reference_stream()] {
        let section = stated(&whole, "startxref");
        let mut original = whole;
        original.extend(std::iter::repeat_n(b'x', 3000));
        let document = Document::open(original.clone()).unwrap();
        assert!(!document.was_recovered(), "it is read by its table");

        let updated = incremental_update(&document, &marked(&document, "yes")).unwrap();
        assert!(updated.starts_with(&original), "every byte is kept");
        assert_eq!(stated(&updated, "/Prev"), section);
        let reopened = Document::open(updated.clone()).unwrap();
        assert!(!reopened.was_recovered(), "the chain is whole");
        assert_eq!(read_back(&updated), "yes");
    }
}

/// `scan-bad.pdf` is one such: its table is whole, and eleven kilobytes that are no PDF follow its
/// `%%EOF`.
#[test]
fn the_corpus_file_with_bytes_after_its_end_takes_an_update() {
    let Some(original) = corpus("scan-bad.pdf") else {
        return;
    };
    let document = Document::open(original.clone()).unwrap();
    assert!(!document.was_recovered(), "it is read by its table");
    let updated = incremental_update(&document, &marked(&document, "yes")).unwrap();
    assert_eq!(stated(&updated, "/Prev"), stated(&original, "startxref"));
    assert!(!Document::open(updated.clone()).unwrap().was_recovered());
    assert_eq!(read_back(&updated), "yes");
}

/// One corpus document, or `None` when the submodule is not checked out.
fn corpus(name: &str) -> Option<Vec<u8>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs")
        .join(name);
    std::fs::read(path).ok()
}

/// §7.6.2 on the way out, over every revision and method §7.6 states.
///
/// The six documents are the ones `encryption.rs` uses to cover the handler's whole matrix —
/// revisions 2, 3, 4 and 6 across RC4, AES-128 and AES-256 — and what this asks of each is the
/// question that matters about a writer: **write a string into it and read the string back**,
/// through the same reader 974 corpus documents go through. A wrong key, a missing pad, an
/// initialisation vector in the wrong place or a `/Length` describing the plaintext all produce a
/// value that does not come back.
///
/// The second assertion is the discriminating one. The plaintext is a sentinel no PDF contains,
/// and it must **not** appear anywhere in the bytes this wrote: a writer that emitted the string
/// in the clear would pass the read-back test on every one of these files, because a reader that
/// decrypts noise into a string is indistinguishable from one handed a string that was never
/// encrypted — until you look at the file.
#[test]
fn a_string_written_into_an_encrypted_document_comes_back_out_of_it() {
    const SENTINEL: &str = "written-by-quorra-7f3a";

    let cases = [
        "bug900822.pdf",
        "issue17215.pdf",
        "issue9972-1.pdf",
        "issue17069.pdf",
        "bug1815476.pdf",
        "issue7665.pdf",
    ];

    let mut checked = 0;
    for name in cases {
        let Some(bytes) = corpus(name) else {
            eprintln!("skipped: doc/pdf.js is not checked out");
            return;
        };
        let document = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).unwrap();
        assert!(document.is_encrypted(), "{name} should carry an /Encrypt");

        let updated = incremental_update(&document, &marked(&document, SENTINEL))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(
            updated.starts_with(&bytes),
            "{name}: §7.5.6 leaves the original contents intact"
        );
        assert_eq!(read_back(&updated), SENTINEL, "{name}");

        let appended = &updated[bytes.len()..];
        assert!(
            !appended
                .windows(SENTINEL.len())
                .any(|window| window == SENTINEL.as_bytes()),
            "{name}: the value was written in the clear into an encrypted file"
        );
        checked += 1;
    }
    assert_eq!(checked, 6, "every listed document should have been checked");
}

/// A stream whose own `/Crypt` filter names a key this reader does not hold is refused by name.
///
/// `auth-event-ef-open.pdf` is §7.6.4.1's "Documents in which only file attachments are
/// encrypted": `/StmF` and `/StrF` are both `Identity`, so the document opens and displays with
/// no password at all, while the attachment's own stream names a crypt filter through §7.6.6's
/// `/Crypt` entry and cannot be read. Writing that object back would need the key the reader
/// never had, and the reader holds it empty — so the update refuses, rather than replacing an
/// unreadable attachment with an empty one.
///
/// `encrypted-attachment.pdf` is the same shape and is *not* the fixture, for two reasons now:
/// its cross-reference table has to be rebuilt by scanning, so it fails one refusal earlier, and
/// it does not open without its password (ADR 1040) — it states no
/// `/AuthEvent`, and Table 25's default of `DocOpen` wants the key before the document is open.
#[test]
fn a_stream_this_reader_holds_no_key_for_is_refused_rather_than_emptied() {
    let Some(bytes) = corpus("auth-event-ef-open.pdf") else {
        eprintln!("skipped: doc/pdf.js is not checked out");
        return;
    };
    let document = Document::open_with_limits(bytes, Limits::DEFAULT).unwrap();
    assert!(document.is_encrypted());

    // The one object in the file whose data this reader could not decrypt.
    let unreadable = (1..64)
        .map(|number| ObjectId {
            number,
            generation: 0,
        })
        .find(|id| {
            document
                .get(*id)
                .as_stream()
                .is_some_and(|stream| stream.decryption_failed)
        })
        .expect("the fixture holds a stream this reader cannot decrypt");

    let mut replacements = BTreeMap::new();
    replacements.insert(unreadable, document.get(unreadable));
    // §7.6.6's error is the stream's, so the refusal names the object rather than the cipher
    // (ADR 3988).
    assert_eq!(
        incremental_update(&document, &replacements).err(),
        Some(UpdateError::UndecryptedStream { object: unreadable })
    );
}

#[test]
fn every_object_type_survives_being_written_and_read() {
    // The serialiser, through the reader that has to accept what it writes. A name with a
    // delimiter in it and a string with a byte outside ASCII are the two shapes where clause 7's
    // escaping rules decide whether the file parses at all.
    let mut dict = Dictionary::new();
    dict.insert(Name::new(&b"Null"[..]), Object::Null);
    dict.insert(Name::new(&b"True"[..]), Object::Boolean(true));
    dict.insert(Name::new(&b"Int"[..]), Object::Integer(-42));
    dict.insert(Name::new(&b"Real"[..]), Object::Real(1.5));
    dict.insert(Name::new(&b"Whole"[..]), Object::Real(3.0));
    dict.insert(
        Name::new(&b"Text"[..]),
        Object::String(vec![0xFE, 0xFF, 0x00, 0x41].into()),
    );
    dict.insert(
        Name::new(&b"Odd Name#"[..]),
        Object::Name(Name::new(&b"a/b"[..])),
    );
    dict.insert(
        Name::new(&b"Array"[..]),
        Object::Array(
            vec![
                Object::Integer(1),
                Object::Reference(ObjectId {
                    number: 2,
                    generation: 0,
                }),
            ]
            .into(),
        ),
    );

    let document = Document::open(classic()).unwrap();
    let mut replacements = BTreeMap::new();
    replacements.insert(
        ObjectId {
            number: 1,
            generation: 0,
        },
        Object::Dictionary({
            let mut catalog = document.catalog().unwrap();
            catalog.insert(Name::new(&b"Probe"[..]), Object::Dictionary(dict.clone()));
            catalog
        }),
    );
    let updated = incremental_update(&document, &replacements).unwrap();

    let reopened = Document::open(updated).unwrap();
    let catalog = reopened.catalog().unwrap();
    let probe = reopened.get_key(&catalog, "Probe");
    let Object::Dictionary(probe) = probe else {
        panic!("the probe survived: {probe:?}");
    };
    for (key, value) in dict.iter() {
        let name = String::from_utf8_lossy(key.as_bytes()).into_owned();
        let read = probe.get(&name);
        if *value == Object::Real(3.0) {
            // §7.3.3 makes an integer and a real two spellings of one type — "PDF provides two
            // types of numeric objects: integer and real" — and a real with no fractional part
            // is written without one, so it reads back as the integer it is. Asserted rather
            // than glossed over, because a writer that produced `3.0` here would be producing a
            // spelling no producer uses.
            assert_eq!(read, Some(&Object::Integer(3)), "{name}");
            continue;
        }
        if *value == Object::Null {
            // §7.3.9: "A dictionary entry whose value is null … shall be treated the same as if
            // the entry does not exist." So the one object type that does *not* survive being
            // written and read is the one the clause says must not.
            assert_eq!(read, None, "{name}");
            continue;
        }
        assert_eq!(read, Some(value), "{name}");
    }
}

/// One row of the newest cross-reference section: the object number, whether it is free, its
/// first field (an offset, or for a free entry the number of the next free object) and its
/// generation.
type Row = (u32, bool, u64, u16);

/// The rows of the section an update appended, in either form, read from the bytes.
///
/// Read here rather than asked of the reader, because the reader resolves no free list (the
/// §7.5.4 ledger row says why) and the list is what these tests are about.
fn appended_rows(updated: &[u8], appended_from: usize) -> Vec<Row> {
    let appended = &updated[appended_from..];
    // At a line's start, so that `startxref` is not taken for it.
    if let Some(at) = appended.windows(6).position(|w| w == b"\nxref\n") {
        let text = String::from_utf8_lossy(&appended[at + 6..]);
        let mut rows = Vec::new();
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            if line.starts_with("trailer") {
                break;
            }
            let mut header = line.split(' ');
            let first: u32 = header.next().unwrap().parse().unwrap();
            let count: u32 = header.next().unwrap().parse().unwrap();
            for number in first..first + count {
                let entry = lines.next().unwrap();
                rows.push((
                    number,
                    entry.ends_with("f "),
                    entry[..10].parse().unwrap(),
                    entry[11..16].parse().unwrap(),
                ));
            }
        }
        return rows;
    }
    // A cross-reference stream: the update's own takes the number one below its `/Size`, and this
    // writer leaves it uncompressed under `/W [1 4 2]`.
    let document = Document::open(updated.to_vec()).unwrap();
    let size = document
        .trailer()
        .get("Size")
        .and_then(Object::as_integer)
        .unwrap();
    let number = u32::try_from(size - 1).unwrap();
    let Object::Stream(stream) = document.get(ObjectId {
        number,
        generation: 0,
    }) else {
        panic!("object {number} is the update's cross-reference stream");
    };
    let index: Vec<i64> = stream
        .dict
        .get("Index")
        .and_then(Object::as_array)
        .unwrap()
        .iter()
        .map(|value| value.as_integer().unwrap())
        .collect();
    let mut records = stream.data.chunks(7);
    let mut rows = Vec::new();
    for pair in index.chunks(2) {
        let first = u32::try_from(pair[0]).unwrap();
        for number in first..first + u32::try_from(pair[1]).unwrap() {
            let record = records.next().unwrap();
            rows.push((
                number,
                record[0] == 0,
                u64::from(u32::from_be_bytes(record[1..5].try_into().unwrap())),
                u16::from_be_bytes(record[5..7].try_into().unwrap()),
            ));
        }
    }
    rows
}

/// The free rows of an appended section, without the update's own cross-reference stream.
fn free_rows(updated: &[u8], appended_from: usize) -> Vec<Row> {
    appended_rows(updated, appended_from)
        .into_iter()
        .filter(|row| row.1)
        .collect()
}

/// ISO 32000-2 §7.5.4: "When an indirect object is deleted, its cross-reference entry shall be
/// marked free and it shall be added to the linked list of free entries. The entry's generation
/// number shall be incremented by 1 to indicate the generation number to be used the next time an
/// object with that object number is created." Object 0 "shall be the head of the linked list of
/// free objects", and "[t]he last free entry (the tail of the linked list) links back to object
/// number 0" — so an update that frees object 4 restates object 0, linking to 4, and 4's entry
/// links back to 0 under generation 1, the shape of Annex H.7.4's stage 3. A second update that
/// frees object 3 puts it at the head and links it to 4, which an earlier section left in the
/// list: the list the file already states is kept, and nothing the update does not rewrite has to
/// change.
#[test]
fn a_freed_object_joins_the_free_list_under_its_next_generation() {
    for (name, source) in [
        ("table", classic()),
        ("stream", with_cross_reference_stream()),
    ] {
        let document = Document::open(source.clone()).unwrap();
        let page_id = ObjectId {
            number: 3,
            generation: 0,
        };
        let contents = ObjectId {
            number: 4,
            generation: 0,
        };
        let mut page = document.get(page_id).as_dict().cloned().unwrap();
        page.remove("Contents");
        let mut replacements = BTreeMap::new();
        replacements.insert(page_id, Object::Dictionary(page));
        let first = incremental_update_freeing(&document, &replacements, &[contents]).unwrap();
        assert_eq!(
            free_rows(&first, source.len()),
            vec![(0, true, 4, 65_535), (4, true, 0, 1)],
            "{name}: object 0 heads the list, 4 is in it at generation 1 and is its tail"
        );

        // The second update takes the page out of the tree and frees it.
        let reopened = Document::open(first.clone()).unwrap();
        assert!(!reopened.was_recovered(), "{name}");
        let tree_id = ObjectId {
            number: 2,
            generation: 0,
        };
        let mut pages = reopened.get(tree_id).as_dict().cloned().unwrap();
        pages.insert(Name::new(&b"Kids"[..]), Object::Array(Vec::new().into()));
        pages.insert(Name::new(&b"Count"[..]), Object::Integer(0));
        let mut replacements = BTreeMap::new();
        replacements.insert(tree_id, Object::Dictionary(pages));
        let second = incremental_update_freeing(&reopened, &replacements, &[page_id]).unwrap();
        assert_eq!(
            free_rows(&second, first.len()),
            vec![(0, true, 3, 65_535), (3, true, 4, 1)],
            "{name}: 3 joins at the head and links to 4, which the first update's section holds"
        );
        let last = Document::open(second).unwrap();
        assert!(!last.was_recovered(), "{name}");
        assert!(
            last.get(page_id).is_null() && last.get(contents).is_null(),
            "{name}"
        );
    }
}

/// The same document as [`classic`], with object 4 at `generation`.
fn classic_with_contents_at(generation: u16) -> Vec<u8> {
    let text = String::from_utf8(classic()).unwrap();
    let text = text
        .replace("/Contents 4 0 R", &format!("/Contents 4 {generation} R"))
        .replace("4 0 obj", &format!("4 {generation} obj"));
    // Both replacements keep every byte count but the generation's own digits, so the table is
    // rebuilt rather than patched.
    let body_end = text.find("xref\n").unwrap();
    let body = &text[..body_end];
    let mut out = body.to_owned();
    let mut offsets: Vec<usize> = body
        .match_indices(" obj\n")
        .map(|(at, _)| body[..at].rfind('\n').unwrap() + 1)
        .collect();
    offsets.sort_unstable();
    let size = offsets.len() + 1;
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for (index, offset) in offsets.iter().enumerate() {
        let entry_generation = if index == 3 { generation } else { 0 };
        let _ = writeln!(out, "{offset:010} {entry_generation:05} n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{body_end}\n%%EOF\n"
    );
    out.into_bytes()
}

/// §7.5.4: "The maximum generation number is 65,535; when a cross-reference entry reaches this
/// value, it shall never be reused." An object at 65,534 is freed at 65,535, the last generation
/// the entry has; one already at 65,535 has no next generation to be given, and its entry stays
/// at 65,535, which is what says no object will take the number again. Both are still added to
/// the list, because the clause's "shall be added to the linked list of free entries" has no
/// exception for either.
#[test]
fn a_freed_object_at_the_last_generations_is_never_reused() {
    for (held, written) in [(65_534_u16, 65_535_u16), (65_535, 65_535)] {
        let source = classic_with_contents_at(held);
        let document = Document::open(source.clone()).unwrap();
        assert!(!document.was_recovered(), "{held}");
        let contents = ObjectId {
            number: 4,
            generation: held,
        };
        let page_id = ObjectId {
            number: 3,
            generation: 0,
        };
        let mut page = document.get(page_id).as_dict().cloned().unwrap();
        page.remove("Contents");
        let mut replacements = BTreeMap::new();
        replacements.insert(page_id, Object::Dictionary(page));
        let updated = incremental_update_freeing(&document, &replacements, &[contents]).unwrap();
        assert_eq!(
            free_rows(&updated, source.len()),
            vec![(0, true, 4, 65_535), (4, true, 0, written)],
            "{held}"
        );
    }
}

/// ISO 32000-2 §14.4: "The first byte string shall be a permanent identifier", which "shall not
/// change when the PDF file is updated". Table 15 asks for a direct `/ID` only beside an `/Encrypt`,
/// so an unencrypted file may state the array, and each string in it, by reference (§7.3.10).
#[test]
fn an_update_keeps_a_permanent_identifier_stated_by_reference() {
    for source in [classic(), with_cross_reference_stream()] {
        let text = String::from_utf8_lossy(&source).into_owned();
        assert!(text.contains("/ID [<0102> <0304>]"), "{text}");
        // The first save states the array and its first string as objects of their own.
        let document = Document::open(source).unwrap();
        let (array, first, chained) = (
            ObjectId::new(20, 0),
            ObjectId::new(21, 0),
            ObjectId::new(22, 0),
        );
        let objects = BTreeMap::from([
            (
                array,
                Object::Array(
                    vec![
                        Object::Reference(chained),
                        Object::String(vec![3, 4].into()),
                    ]
                    .into(),
                ),
            ),
            (first, Object::String(vec![1, 2].into())),
            (chained, Object::Reference(first)),
        ]);
        let mut by_reference = incremental_update(&document, &objects).unwrap();
        // The writer states the entry directly, so it is written over in place, at its length.
        let at = by_reference
            .windows(4)
            .rposition(|window| window == b"/ID ")
            .unwrap();
        let close = at + by_reference[at..].iter().position(|b| *b == b']').unwrap();
        for byte in &mut by_reference[at + 4..=close] {
            *byte = b' ';
        }
        by_reference[at + 4..at + 10].copy_from_slice(b"20 0 R");

        let document = Document::open(by_reference).unwrap();
        assert!(!document.was_recovered());
        let saved = incremental_update(&document, &marked(&document, "saved")).unwrap();
        let after = Document::open(saved).unwrap();
        let stated = after
            .trailer()
            .get("ID")
            .and_then(Object::as_array)
            .unwrap();
        assert_eq!(
            stated[0],
            Object::String(vec![1, 2].into()),
            "the permanent identifier is the file's own"
        );
        assert_ne!(stated[1], Object::String(vec![3, 4].into()));
    }
}

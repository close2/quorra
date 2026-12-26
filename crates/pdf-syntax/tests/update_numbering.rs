//! How an incremental update numbers its own objects, and what an update of nothing writes
//! (ISO 32000-2 §7.5.4, §7.5.5, §7.5.6, §7.5.8; review 2363 findings W01 and W02).
//!
//! W01: Table 15's `/Size` "shall be 1 greater than the highest object number defined in the
//! PDF file", and a file can state a smaller one while its sections index more. The update's
//! cross-reference stream is an object of its own, so a number taken from the trailer's `/Size`
//! alone can be an object in use, which the newest section would then name as the stream
//! (ADR 4020).
//!
//! W02: §7.5.4 has an `xref` line followed by "one or more cross-reference subsections", so a
//! save with nothing to write writes no section at all (ADR 4021).

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::write::{
    UpdateError, incremental_update, incremental_update_extending, incremental_update_freeing,
};

/// Objects 1 to 8 of both fixtures: a catalog, a page tree with one page whose `/F1` is
/// object 8, its contents, three plain dictionaries, and the font.
const OBJECTS: [&str; 8] = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << /Font << /F1 8 0 R >> >> /Contents 4 0 R >>",
    "<< /Length 0 >>\nstream\n\nendstream",
    "<< /Marked (no) >>",
    "<< /Spare 6 >>",
    "<< /Spare 7 >>",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
];

/// The fixture's `/Size`, which understates the sections' highest object number, 9.
///
/// Eight and not less, because Table 15's `/Size` row has a reader ignore "\[a]ny object in a
/// cross-reference section whose number is greater than this value" (ADR 5933): under `/Size 8`
/// only object 9 is ignored, so the font, object 8, is still read — and is the very number an
/// update that took its own from `/Size` alone would overwrite.
const UNDERSTATED_SIZE: u32 = 8;

/// Writes objects 1 to 8, returning the file so far and each object's offset.
fn body() -> (Vec<u8>, Vec<usize>) {
    let mut out = Vec::from(&b"%PDF-1.7\n"[..]);
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(OBJECTS) {
        offsets.push(out.len());
        let mut text = String::new();
        let _ = write!(text, "{number} 0 obj\n{object}\nendobj\n");
        out.extend_from_slice(text.as_bytes());
    }
    (out, offsets)
}

/// A §7.5.4 table indexing objects 0 to 9 (object 9 a plain dictionary) under `/Size 8`.
fn classic_understating() -> Vec<u8> {
    let (mut out, mut offsets) = body();
    offsets.push(out.len());
    out.extend_from_slice(b"9 0 obj\n<< /Spare 9 >>\nendobj\n");
    let xref_at = out.len();
    let mut text = String::from("xref\n0 10\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(text, "{offset:010} 00000 n ");
    }
    let _ = write!(
        text,
        "trailer\n<< /Size {UNDERSTATED_SIZE} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.extend_from_slice(text.as_bytes());
    out
}

/// A §7.5.8 cross-reference stream, object 9, whose `/Index [0 10]` indexes objects 0 to 9
/// under `/Size 8`: review 2363's reproduction of W01, its `/Size` one higher.
fn stream_understating() -> Vec<u8> {
    let (mut out, offsets) = body();
    let xref_at = out.len();
    let mut data = vec![0, 0, 0, 0, 0, 255, 255];
    for offset in offsets.iter().chain([&xref_at]) {
        data.push(1);
        data.extend_from_slice(&u32::try_from(*offset).unwrap().to_be_bytes());
        data.extend_from_slice(&0_u16.to_be_bytes());
    }
    let mut header = String::new();
    let _ = write!(
        header,
        "9 0 obj\n<< /Type /XRef /Size {UNDERSTATED_SIZE} /Index [0 10] /W [1 4 2] /Root 1 0 R /ID [<0102> <0304>] /Length {} >>\nstream\n",
        data.len()
    );
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(&data);
    let mut tail = String::new();
    let _ = write!(tail, "\nendstream\nendobj\nstartxref\n{xref_at}\n%%EOF\n");
    out.extend_from_slice(tail.as_bytes());
    out
}

/// One replacement: object 5 with `/Marked (yes)`.
fn object_five_marked() -> BTreeMap<ObjectId, Object> {
    let mut five = Dictionary::new();
    five.insert(
        Name::new(&b"Marked"[..]),
        Object::String(b"yes".to_vec().into()),
    );
    BTreeMap::from([(
        ObjectId {
            number: 5,
            generation: 0,
        },
        Object::Dictionary(five),
    )])
}

const FONT: ObjectId = ObjectId {
    number: 8,
    generation: 0,
};

/// The object number the last `startxref` of `bytes` points at: §7.5.8's stream is an object,
/// so its section begins `N G obj`.
fn newest_section_object_number(bytes: &[u8]) -> u32 {
    let at = bytes
        .windows(b"startxref".len())
        .rposition(|window| window == b"startxref")
        .expect("a startxref");
    let offset: usize = first_number(&bytes[at.saturating_add(b"startxref".len())..]);
    first_number(&bytes[offset..])
}

/// The first whitespace-delimited token of `bytes`, read as a number.
fn first_number<T: std::str::FromStr>(bytes: &[u8]) -> T {
    let token: Vec<u8> = bytes
        .iter()
        .skip_while(|byte| byte.is_ascii_whitespace())
        .take_while(|byte| byte.is_ascii_digit())
        .copied()
        .collect();
    std::str::from_utf8(&token)
        .ok()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or_else(|| panic!("a number at {:?}", &bytes[..bytes.len().min(16)]))
}

fn size_of(document: &Document) -> i64 {
    document
        .trailer()
        .get("Size")
        .and_then(Object::as_integer)
        .expect("the update states /Size")
}

#[test]
fn a_stream_update_numbers_past_every_stated_entry_whatever_size_says() {
    let source = stream_understating();
    let document = Document::open(source.clone()).unwrap();
    let font = document.get(FONT);
    assert!(
        font.as_dict().is_some(),
        "the fixture's object 8 is its font"
    );

    let updated = incremental_update_freeing(&document, &object_five_marked(), &[]).unwrap();
    assert!(
        updated.starts_with(&source),
        "§7.5.6 leaves the original intact"
    );

    assert!(
        newest_section_object_number(&updated) >= 10,
        "the update's cross-reference stream takes a number no section has stated"
    );
    let reopened = Document::open(updated).unwrap();
    assert!(
        size_of(&reopened) >= 11,
        "Table 15's /Size is one past the stream's own number"
    );
    assert_eq!(
        reopened.get(FONT),
        font,
        "object 8 is still the page's font"
    );
}

#[test]
fn a_table_update_states_a_size_past_every_stated_entry_whatever_size_says() {
    let document = Document::open(classic_understating()).unwrap();
    let updated = incremental_update(&document, &object_five_marked()).unwrap();
    let reopened = Document::open(updated).unwrap();
    assert!(
        size_of(&reopened) >= 10,
        "Table 15's /Size is one past object 9, which the file's own table indexes"
    );
    assert_eq!(reopened.get(FONT), document.get(FONT));
}

#[test]
fn an_update_of_nothing_is_the_file_unchanged_in_either_form() {
    for source in [classic_understating(), stream_understating()] {
        let document = Document::open(source.clone()).unwrap();
        let updated = incremental_update(&document, &BTreeMap::new()).unwrap();
        assert_eq!(
            updated, source,
            "an `xref` with no subsection under it is not a §7.5.4 section, so nothing is appended"
        );
    }
}

/// A trailer entry alone, which a stream section can carry (it lists its own entry) and a
/// table section cannot (it would have no subsection).
fn info_only() -> Dictionary {
    let mut additions = Dictionary::new();
    additions.insert(
        Name::new(&b"Info"[..]),
        Object::Reference(ObjectId {
            number: 6,
            generation: 0,
        }),
    );
    additions
}

#[test]
fn a_trailer_only_update_is_refused_by_name_where_the_section_is_a_table() {
    let document = Document::open(classic_understating()).unwrap();
    assert_eq!(
        incremental_update_extending(&document, &BTreeMap::new(), &[], &info_only()),
        Err(UpdateError::TrailerOnly)
    );
}

#[test]
fn a_trailer_only_update_is_written_where_the_section_is_a_stream() {
    let document = Document::open(stream_understating()).unwrap();
    let updated =
        incremental_update_extending(&document, &BTreeMap::new(), &[], &info_only()).unwrap();
    let reopened = Document::open(updated).unwrap();
    assert_eq!(
        reopened
            .trailer()
            .get("Info")
            .and_then(Object::as_reference),
        Some(ObjectId {
            number: 6,
            generation: 0,
        })
    );
    assert_eq!(reopened.get(FONT), document.get(FONT));
}

/// ISO 32000-2 §7.3.10: a reference to an undefined object is one to the null object. The section
/// an update appends as §7.5.8's stream is an object the file did not have, so it takes no number
/// the file names either (ADR 10334).
#[test]
fn an_update_s_own_stream_is_not_what_a_lost_object_s_reference_names() {
    let mut source = stream_understating();
    respelled(&mut source, b"/Size 8 /Index", b"/Size 10/Index");
    respelled(&mut source, b"<< /Spare 6 >>", b"<< /S 10 0 R>>");
    let document = Document::open(source).unwrap();
    assert!(!document.was_recovered(), "its own section is read");
    assert_eq!(document.get(TENTH), Object::Null);
    let updated = incremental_update(&document, &object_five_marked()).unwrap();
    let number = newest_section_object_number(&updated);
    assert_eq!(number, 11);
    let updated = Document::open(updated).unwrap();
    assert_eq!(updated.get(TENTH), Object::Null, "it is lost still");
}

const TENTH: ObjectId = ObjectId {
    number: 10,
    generation: 0,
};

/// Writes `new` over the one `old` in `file`: they are of one length, so every offset stands.
fn respelled<const LENGTH: usize>(file: &mut [u8], old: &[u8; LENGTH], new: &[u8; LENGTH]) {
    let at = file
        .windows(LENGTH)
        .position(|window| window == old)
        .unwrap();
    file[at..at.saturating_add(LENGTH)].copy_from_slice(new);
}

/// A file under a cross-reference stream whose page is object 8,388,000 and whose contents are the
/// object after it, so that few numbers are left past them (ISO 32000-1 Table C.1's 8,388,607).
fn near_the_last_number() -> Vec<u8> {
    let mut out = Vec::from(&b"%PDF-1.7\n"[..]);
    let mut offsets = Vec::new();
    for (number, object) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>"),
        (2, "<< /Type /Pages /Kids [8388000 0 R] /Count 1 >>"),
        (
            8_388_000,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 8388001 0 R >>",
        ),
        (8_388_001, "<< /Length 4 >>\nstream\n1 w \nendstream"),
    ] {
        offsets.push(out.len());
        let mut text = String::new();
        let _ = write!(text, "{number} 0 obj\n{object}\nendobj\n");
        out.extend_from_slice(text.as_bytes());
    }
    let xref_at = out.len();
    offsets.insert(2, xref_at);
    let mut data = vec![0, 0, 0, 0, 0, 255, 255];
    for offset in offsets {
        data.push(1);
        data.extend_from_slice(&u32::try_from(offset).unwrap().to_be_bytes());
        data.extend_from_slice(&0_u16.to_be_bytes());
    }
    let mut header = String::new();
    let _ = write!(
        header,
        "3 0 obj\n<< /Type /XRef /Size 8388002 /Index [0 4 8388000 2] /W [1 4 2] /Root 1 0 R /Length {} >>\nstream\n",
        data.len()
    );
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(&data);
    let mut tail = String::new();
    let _ = write!(tail, "\nendstream\nendobj\nstartxref\n{xref_at}\n%%EOF\n");
    out.extend_from_slice(tail.as_bytes());
    out
}

/// §7.5.6 leaves what an update does not write as it was, and the object after the highest one it
/// writes is the page's contents.
#[test]
fn an_update_s_own_stream_takes_no_object_in_use_where_the_numbers_end() {
    let page = ObjectId {
        number: 8_388_000,
        generation: 0,
    };
    let contents = ObjectId {
        number: 8_388_001,
        generation: 0,
    };
    let document = Document::open(near_the_last_number()).unwrap();
    assert!(!document.was_recovered(), "its own section is read");
    let mut edited = document.get(page).as_dict().unwrap().clone();
    edited.insert(Name::new(&b"Rotate"[..]), Object::Integer(90));
    let edits = BTreeMap::from([(page, Object::Dictionary(edited))]);
    let updated = incremental_update(&document, &edits).unwrap();
    let number = newest_section_object_number(&updated);
    assert_eq!(number, 4, "the first number nothing states or names");
    let reopened = Document::open(updated).unwrap();
    assert_eq!(reopened.get(contents), document.get(contents));
    assert_eq!(reopened.get(page), edits[&page]);
}

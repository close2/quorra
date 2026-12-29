//! An object whose entry did not move, and which an update made to read otherwise (ISO 32000-2
//! §12.8.2.2.2, §7.5.4, §7.5.7, §7.5.8, §7.3.8.2), with the same storage used honestly beside it.

use std::collections::BTreeMap;

use super::what_a_change_was::{
    LEVELS, compared, permitted, refused, refused_or_not_ranked, signed_with_page, total_locked,
};
use super::*;

/// A page drawing object 6.
const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R >>";
/// That content.
const CONTENT: &str = "<< /Length 9 >>\nstream\n1 1 11 11\nendstream";
/// The catalog with a store, object 90, and a form of objects 5 and 6.
const STORED: &str = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                      /AcroForm << /Fields [5 0 R] /SigFlags 3 >> /DSS 90 0 R >>";
/// A store of one certificate, object 91.
const STORE: &str = "<< /Type /DSS /Certs [91 0 R] >>";

/// Where `needle` first stands in `bytes`.
fn place(bytes: &[u8], needle: &str) -> usize {
    std::str::from_utf8(bytes)
        .expect("ascii")
        .find(needle)
        .expect("the fixture holds it")
}

/// Where the newest section of `bytes` stands.
fn newest(bytes: &[u8]) -> usize {
    let text = std::str::from_utf8(bytes).expect("ascii");
    text.rfind("startxref\n")
        .and_then(|at| text[at..].lines().nth(1))
        .and_then(|line| line.trim().parse().ok())
        .expect("the previous section")
}

/// Appends `objects`, whole as the file states them, under a cross-reference stream, object 99,
/// with a record for each of them and `records` beside those: number, type and both fields.
pub(super) fn under_a_table_stream(
    bytes: &mut Vec<u8>,
    objects: &[(u32, &str)],
    records: &[(u32, u8, usize, u32)],
    entries: &str,
) {
    let previous = newest(bytes);
    let mut out = String::new();
    let mut all = records.to_vec();
    for (number, body) in objects {
        all.push((*number, 1, bytes.len().saturating_add(out.len()), 0));
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let table = bytes.len().saturating_add(out.len());
    all.push((99, 1, table, 0));
    let (mut index, mut data) = (String::new(), String::new());
    for (number, kind, second, third) in all {
        let _ = write!(index, "{number} 1 ");
        let _ = write!(data, "{kind:02x}{second:08x}{third:08x}");
    }
    let _ = write!(
        out,
        "99 0 obj\n<< /Type /XRef /Size 100 /Root 1 0 R /Prev {previous} /W [1 4 4] \
         /Index [{index}] /Filter /ASCIIHexDecode /Length {} {entries} >>\nstream\n{data}>\n\
         endstream\nendobj\nstartxref\n{table}\n%%EOF\n",
        data.len().saturating_add(1),
    );
    bytes.extend_from_slice(out.as_bytes());
}

/// The body of an object stream holding `members`.
pub(super) fn packed(members: &[(u32, &str)], entries: &str) -> String {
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
        heads.len().saturating_add(bodies.len()),
    )
}

/// A signed file whose objects 1 to 5 are the fixture's, `plain` beside them, and `carried` in
/// object stream 50 with the body `stream`, all under a cross-reference stream, object 60.
pub(super) fn signed_with_a_stream(
    page: &str,
    plain: &[(u32, &str)],
    carried: &[u32],
    stream: &str,
) -> Vec<u8> {
    let mut objects = vec![
        (1, CATALOG),
        (2, "<< /Type /Pages /Count 1 /Kids [3 0 R] >>"),
        (3, page),
        (4, SIGNATURE),
        (
            5,
            "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
        ),
    ];
    objects.retain(|(number, _)| !carried.contains(number));
    objects.extend_from_slice(plain);
    objects.push((50, stream));
    let mut out = String::from("%PDF-1.7\n");
    let (mut index, mut data) = (String::new(), String::new());
    for (number, body) in objects {
        let _ = write!(index, "{number} 1 ");
        let _ = write!(data, "01{:08x}00000000", out.len());
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    for (at, number) in carried.iter().enumerate() {
        let _ = write!(index, "{number} 1 ");
        let _ = write!(data, "0200000032{at:08x}");
    }
    let table = out.len();
    let _ = write!(index, "60 1");
    let _ = write!(data, "01{table:08x}00000000");
    let _ = write!(
        out,
        "60 0 obj\n<< /Type /XRef /Size 90 /Root 1 0 R /W [1 4 4] /Index [{index}] \
         /Filter /ASCIIHexDecode /Length {} >>\nstream\n{data}>\nendstream\nendobj\n\
         startxref\n{table}\n%%EOF\n",
        data.len().saturating_add(1),
    );
    let mut bytes = out.into_bytes();
    fill_in_the_range(&mut bytes);
    bytes
}

/// Asserts that no level permits what changed in `bytes`.
fn refused_at_every_level(bytes: &[u8]) {
    let comparison = compared(bytes.to_vec());
    for level in LEVELS {
        refused_or_not_ranked(&comparison, level);
    }
}

/// **An entry of an update may name the place of a signed object as an object stream's.**
/// §7.5.8.3's type 2 entry gives "the object number of the object stream in which this object is
/// stored", and nothing keeps that stream from being filed where another object stands: the header
/// there disproves the entry and the reader finds the stream by its own. The object then has the
/// key of its signed place and the content of the update.
#[test]
fn an_object_filed_in_a_stream_at_its_own_signed_place_is_changed() {
    let catalog = CATALOG.replace("[5 0 R]", "[5 0 R 6 0 R]");
    let field = "<< /FT /Tx /T (Total) /V (100) >>";
    let mut bytes = signed_file_under(&catalog, &[field]);
    let at = place(&bytes, "6 0 obj");
    let stream = packed(&[(6, "<< /FT /Tx /T (Total) /V (900) >>")], "");
    let appended = bytes.len();
    bytes.extend_from_slice(format!("80 0 obj\n{stream}\nendobj\n").as_bytes());
    let records = [(6, 2, 80, u32::MAX), (80, 1, at, 0)];
    under_a_table_stream(&mut bytes, &[], &records, "");
    assert!(appended > at);
    let document = Document::open(bytes.clone()).expect("a valid file");
    let read = document.get(document.defined_id(6));
    let value = read.as_dict().and_then(|dict| dict.get("V")).cloned();
    assert_eq!(value, Some(pdf_syntax::Object::String(b"900"[..].into())));

    let comparison = compared(bytes);
    assert_eq!(comparison.changes().redefined.named(), [6]);
    refused(&comparison, Modification::None);
    // Filling in is what it is, and level 2 permits that; a lock on the field does not.
    permitted(&comparison, Modification::FormFilling);
    assert!(matches!(
        comparison.against_transform(&transform(FieldSelection::Include(vec![
            "Total".to_owned()
        ]))),
        Ok(FieldJudgement::CoveredFieldChanged { .. })
    ));
}

/// The same with a page's content in a signed object stream's dictionary's place: the update's
/// stream is filed where the signed one is, and holds the page under the index it had.
#[test]
fn a_member_filed_in_another_stream_at_the_signed_streams_place_is_changed() {
    let stream = packed(&[(3, PAGE)], "");
    let plain = [
        (6, CONTENT),
        (7, "<< /Length 9 >>\nstream\n9 9 99 99\nendstream"),
    ];
    let mut bytes = signed_with_a_stream(PAGE, &plain, &[3], &stream);
    let at = place(&bytes, "50 0 obj");
    let other = packed(&[(3, &PAGE.replace("6 0 R", "7 0 R"))], "");
    bytes.extend_from_slice(format!("80 0 obj\n{other}\nendobj\n").as_bytes());
    let records = [(3, 2, 80, 0), (80, 1, at, 0)];
    under_a_table_stream(&mut bytes, &[], &records, "");
    refused_at_every_level(&bytes);
}

/// **An object the signed table misplaces is the last one in the file that bears its number**, so
/// an update need not list what it replaces such an object with. The store beside it, alone, is
/// permitted: the file read as damaged before and reads the same after.
#[test]
fn an_object_found_by_its_header_is_compared_as_it_is_found() {
    let mut signed = signed_with_page(CATALOG, PAGE, &[CONTENT]);
    let at = place(&signed, "6 0 obj");
    let (right, wrong) = (format!("{at:010} 00000 n"), format!("{:010} 00000 n", 12));
    let entry = place(&signed, &right);
    signed.splice(entry..entry.saturating_add(right.len()), wrong.into_bytes());
    let store = [
        (1, STORED),
        (90, STORE),
        (91, "<< /Length 4 >>\nstream\ncert\nendstream"),
    ];
    let mut honest = signed.clone();
    update(&mut honest, &store, &[], 1);
    permitted(&compared(honest), Modification::None);

    let mut bytes = signed;
    bytes.extend_from_slice(b"6 0 obj\n<< /Length 9 >>\nstream\n2 2 22 22\nendstream\nendobj\n");
    update(&mut bytes, &store, &[], 1);
    refused_at_every_level(&bytes);
}

/// The same where the table declared the object's entry and does not hold it: neither table then
/// describes the number, and the file's headers do.
#[test]
fn an_object_whose_entry_was_declared_and_not_read_is_compared_as_it_is_found() {
    let mut bytes = signed_with_a_stream(PAGE, &[(6, CONTENT)], &[], &packed(&[], ""));
    // The last subsection says two entries, 60 and 61, where the data ends after one.
    let index = place(&bytes, " 60 1] ");
    bytes.splice(index..index.saturating_add(7), b" 60 2] ".to_vec());
    let page = place(&bytes, "/Contents 6 0 R >>");
    bytes.splice(
        page..page.saturating_add(18),
        b"/Contents 61 0 R>>".to_vec(),
    );
    let mut honest = bytes.clone();
    let store = [
        (1, STORED),
        (90, STORE),
        (91, "<< /Length 4 >>\nstream\ncert\nendstream"),
    ];
    under_a_table_stream(&mut honest, &store, &[], "");
    permitted(&compared(honest), Modification::None);

    bytes.extend_from_slice(b"61 0 obj\n<< /Length 9 >>\nstream\n2 2 22 22\nendstream\nendobj\n");
    under_a_table_stream(&mut bytes, &store, &[], "");
    refused_at_every_level(&bytes);
}

/// **A stream's stated length is confirmed by the `endstream` that stands there** (§7.3.8.2), and
/// one that reaches past the signed revision is confirmed by what an update writes. The stream
/// then holds the update's marks although its own bytes are the ones that were signed.
#[test]
fn a_stream_whose_length_reaches_into_the_update_is_changed() {
    let content = "<< /Length 2000 >>\nstream\n1 1 11 11\nendstream";
    let signed = signed_with_page(CATALOG, PAGE, &[content]);
    let data = place(&signed, "1 1 11 11");
    let ends = data.saturating_add(2000);
    let head = "91 0 obj\n<< /Length 3000 >>\nstream\n";
    let mut bytes = signed.clone();
    let marks = ends.saturating_sub(bytes.len().saturating_add(head.len()));
    let mut stream = format!(
        "<< /Length 3000 >>\nstream\n{:marks$}\nendstream\n",
        " 2 2 22 22 re f"
    );
    let from = "<< /Length 3000 >>\nstream\n".len();
    while stream.len() < from.saturating_add(3000) {
        stream.push('%');
    }
    stream.push_str("\nendstream");
    let store = [(91, stream.as_str()), (90, STORE), (1, STORED)];
    update(&mut bytes, &store, &[], 1);
    let document = Document::open(bytes.clone()).expect("a valid file");
    let read = document.get(document.defined_id(6));
    let length = read.as_stream().map(|stream| stream.data.len());
    assert_eq!(length, Some(2000), "the update's bytes are the page's");
    refused_at_every_level(&bytes);

    let mut honest = signed;
    let certificate = "<< /Length 4 >>\nstream\ncert\nendstream";
    update(
        &mut honest,
        &[(91, certificate), (90, STORE), (1, STORED)],
        &[],
        1,
    );
    permitted(&compared(honest), Modification::None);
}

/// An indirect `/Length` of a signed stream, written again by an update that also uses it for a
/// certificate's: the object is the store's, and the page's content is one byte shorter.
#[test]
fn a_stream_whose_indirect_length_an_update_moved_is_changed() {
    let content = "<< /Length 7 0 R >>\nstream\n1 1 endstream 11\nendstream";
    let signed = signed_with_page(CATALOG, PAGE, &[content, "16"]);
    let mut bytes = signed;
    let store = [
        (7, "4"),
        (1, STORED),
        (90, STORE),
        (91, "<< /Length 7 0 R >>\nstream\ncert\nendstream"),
    ];
    update(&mut bytes, &store, &[], 1);
    refused_at_every_level(&bytes);
}

/// **What a signed object stream's dictionary refers to decides how its members are read**
/// (§7.5.7, Table 16), and nothing names an object stream. An update writes `/First`'s object
/// again as a certificate's `/Length`, and the page's content is another object's.
#[test]
fn a_member_is_changed_where_the_streams_own_parameters_are() {
    // The header is `3 0 `; `/First` 4 reads the first page, and past it the second.
    let other = PAGE.replace("6 0 R", "7 0 R");
    let first = 4_usize;
    let second = first.saturating_add(PAGE.len()).saturating_add(1);
    let data = format!("3 0 {PAGE} {other} ");
    let stream = format!(
        "<< /Type /ObjStm /N 1 /First 70 0 R /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    );
    let plain = [
        (6, CONTENT),
        (7, "<< /Length 9 >>\nstream\n9 9 99 99\nendstream"),
        (70, "4"),
    ];
    let signed = signed_with_a_stream(PAGE, &plain, &[3], &stream);
    let parameter = second.to_string();
    let certificate = format!(
        "<< /Length 70 0 R >>\nstream\n{:second$}\nendstream",
        "cert"
    );
    let mut bytes = signed;
    let store = [
        (70, parameter.as_str()),
        (1, STORED),
        (90, STORE),
        (91, certificate.as_str()),
    ];
    under_a_table_stream(&mut bytes, &store, &[], "");
    let document = Document::open(bytes.clone()).expect("a valid file");
    let page = document.get(document.defined_id(3));
    let draws = page
        .as_dict()
        .and_then(|page| page.get("Contents"))
        .cloned();
    assert!(matches!(draws, Some(pdf_syntax::Object::Reference(id)) if id.number == 7));
    refused_at_every_level(&bytes);
}

/// The honest update of a file that keeps its objects in object streams, `/Extends` naming the
/// signed one (Table 16), with an indirect `/Length` nobody touched: a store and nothing else.
#[test]
fn a_store_added_to_a_file_of_object_streams_leaves_every_object_as_it_was() {
    let stream = packed(&[(3, PAGE), (1, CATALOG)], "/DL 70 0 R");
    let plain = [
        (6, "<< /Length 71 0 R >>\nstream\n1 1 11 11\nendstream"),
        (70, "4"),
        (71, "9"),
    ];
    let mut bytes = signed_with_a_stream(PAGE, &plain, &[3, 1], &stream);
    let added = packed(&[(1, STORED), (90, STORE)], "/Extends 50 0 R");
    under_a_table_stream(
        &mut bytes,
        &[
            (80, added.as_str()),
            (91, "<< /Length 4 >>\nstream\ncert\nendstream"),
        ],
        &[(1, 2, 80, 0), (90, 2, 80, 1)],
        "",
    );
    let comparison = compared(bytes);
    assert_eq!(comparison.changes().redefined.named(), [1]);
    permitted(&comparison, Modification::None);
}

/// A hybrid-reference update (§7.5.8.4): the entries that hide in `/XRefStm` are read as any other,
/// so a store there is a store and a page's content there is a changed page.
#[test]
fn an_update_hidden_in_a_hybrid_section_is_read() {
    for (content, honest) in [("1 1 11 11", true), ("2 2 22 22", false)] {
        let mut bytes = signed_with_page(CATALOG, PAGE, &[CONTENT]);
        let previous = newest(&bytes);
        let mut out = String::new();
        let mut placed = Vec::new();
        let content = format!("<< /Length 9 >>\nstream\n{content}\nendstream");
        for (number, body) in [
            (1, STORED),
            (90, STORE),
            (91, "<< /Length 4 >>\nstream\ncert\nendstream"),
            (6, content.as_str()),
        ] {
            placed.push((number, bytes.len().saturating_add(out.len())));
            let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
        }
        let stream = bytes.len().saturating_add(out.len());
        let mut data = String::new();
        for (_, at) in &placed {
            let _ = write!(data, "01{at:08x}00");
        }
        let _ = write!(
            out,
            "99 0 obj\n<< /Type /XRef /Size 100 /W [1 4 1] /Index [1 1 90 1 91 1 6 1] \
             /Filter /ASCIIHexDecode /Length {} >>\nstream\n{data}>\nendstream\nendobj\n",
            data.len().saturating_add(1),
        );
        let table = bytes.len().saturating_add(out.len());
        let _ = write!(
            out,
            "xref\n99 1\n{stream:010} 00000 n \ntrailer\n<< /Size 100 /Root 1 0 R \
             /Prev {previous} /XRefStm {stream} >>\nstartxref\n{table}\n%%EOF\n",
        );
        bytes.extend_from_slice(out.as_bytes());
        if honest {
            permitted(&compared(bytes), Modification::None);
        } else {
            refused_at_every_level(&bytes);
        }
    }
}

/// An update whose section skips the signed one in its `/Prev` chain, and one that frees an
/// object, both take from the document what was signed.
#[test]
fn an_object_the_chain_no_longer_reaches_or_the_update_freed_is_gone() {
    let mut freed = signed_with_page(CATALOG, PAGE, &[CONTENT]);
    update(&mut freed, &[], &[6], 1);
    refused_at_every_level(&freed);

    // Two signed sections, the update naming the older one.
    let mut signed = signed_with_page(
        CATALOG,
        PAGE,
        &["<< /Length 9 >>\nstream\n0 0 00 00\nendstream"],
    );
    let oldest = newest(&signed);
    update(&mut signed, &[(6, CONTENT)], &[], 1);
    fill_again(&mut signed);
    let newer = newest(&signed);
    let mut bytes = signed;
    update(&mut bytes, &[(91, "null")], &[], 1);
    let from = std::str::from_utf8(&bytes)
        .expect("ascii")
        .rfind(&format!("/Prev {newer}"))
        .expect("the last /Prev");
    let to = format!("/Prev {newer}").len();
    bytes.splice(
        from..from.saturating_add(to),
        format!("/Prev {oldest:0width$}", width = newer.to_string().len()).into_bytes(),
    );
    refused_at_every_level(&bytes);
}

/// Points the signature's range at the whole of `bytes` again, once an update has been added.
fn fill_again(bytes: &mut Vec<u8>) {
    let at = place(bytes, "/ByteRange [");
    let from = at.saturating_add("/ByteRange [".len());
    let zero = "0000000000 0000000000 0000000000 0000000000";
    bytes.splice(from..from.saturating_add(zero.len()), zero.bytes());
    fill_in_the_range(bytes);
}

/// Junk ahead of the header moves the place offsets are counted from, in both states alike.
#[test]
fn bytes_ahead_of_the_header_leave_the_comparison_as_it_is() {
    let junk = |mut bytes: Vec<u8>| {
        // Inserted after the update was built, so every stated offset counts from the header.
        bytes.splice(0..0, *b"junk\n");
        fill_again_with(&mut bytes);
        bytes
    };
    let store = [
        (1, STORED),
        (90, STORE),
        (91, "<< /Length 4 >>\nstream\ncert\nendstream"),
    ];
    let mut honest = signed_with_page(CATALOG, PAGE, &[CONTENT]);
    update(&mut honest, &store, &[], 1);
    permitted(&compared(junk(honest)), Modification::None);
    let mut changed = signed_with_page(CATALOG, PAGE, &[CONTENT]);
    let content = "<< /Length 9 >>\nstream\n2 2 22 22\nendstream";
    update(&mut changed, &[(6, content)], &[], 1);
    refused_at_every_level(&junk(changed));
}

/// Points the range at the first revision of `bytes`, whose bytes moved.
fn fill_again_with(bytes: &mut Vec<u8>) {
    let text = String::from_utf8(bytes.clone()).expect("ascii");
    let first = text.find("%%EOF\n").expect("a revision").saturating_add(6);
    let update = bytes.split_off(first);
    fill_again(bytes);
    bytes.extend_from_slice(&update);
}

/// **A file whose page tree leads to no page has its pages found by a scan of the whole file**,
/// which reads what an update appended whether or not a table lists it. The two states are then
/// not two tables' word, and are not put beside each other.
#[test]
fn a_signed_file_with_no_page_in_its_tree_is_not_compared_with_an_updated_one() {
    let mut bytes = signed_file_over(
        CATALOG,
        "<< /Type /Pages /Count 1 /Kids [] >>",
        SIGNATURE,
        &[],
    );
    let read = |bytes: &[u8]| {
        let document = Document::open(bytes.to_vec()).expect("a valid file");
        Comparison::of(&only_signature(&document), &document).err()
    };
    assert_eq!(read(&bytes).map(|_| ()), None);
    bytes.extend_from_slice(
        b"70 0 obj\n<< /Type /Page /Parent 2 0 R /Contents 6 0 R /Bad ] >>\nendobj\n",
    );
    update(&mut bytes, &[(91, "null")], &[], 1);
    assert!(matches!(
        read(&bytes),
        Some(NotComparable::RecoveredByScan { which: "signed" })
    ));
}

/// Nothing was appended, so nothing is read again, and a lock has nothing to report.
#[test]
fn a_file_nothing_was_appended_to_is_one_state() {
    let content = "<< /Length 2000 >>\nstream\n1 1 11 11\nendstream";
    let comparison = compared(signed_with_page(CATALOG, PAGE, &[content]));
    assert!(comparison.changes().is_empty());
    assert!(matches!(
        total_locked(signed_with_page(CATALOG, PAGE, &[CONTENT]), &[]),
        FieldJudgement::NoChangeToRank
    ));
}

/// Whether the first signature of `bytes` was compared with the whole of it, and what `None` said.
fn read_one_way(bytes: &[u8]) -> Result<Comparison, NotComparable> {
    let document = Document::open(bytes.to_vec()).expect("a valid file");
    Comparison::of(&only_signature(&document), &document)
}

/// `data` as a zlib stream of one stored block (RFC 1950, RFC 1951 section 3.2.4), in hexadecimal.
fn stored(data: &[u8]) -> String {
    let (mut low, mut high) = (1_u32, 0_u32);
    for byte in data {
        low = low.wrapping_add(u32::from(*byte)) % 65_521;
        high = high.wrapping_add(low) % 65_521;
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

/// A signed file whose page draws object 31, a member of stream 50 beside object 30: `6 0 R` where
/// the stream's predictor is read from `parameters`, and `16 0 R` where nothing is.
///
/// PNG's predictor has a tag byte before the row. Read without it, every member begins one byte
/// earlier: 30 is a dictionary either way.
fn signed_with_parameters(parameters: &str) -> Vec<u8> {
    let page = PAGE.replace("6 0 R", "31 0 R");
    let held = " << /Predictor 12 /Columns 80 >>";
    let bodies = format!("{held} 16 0 R ");
    let second = held.len().saturating_add(2);
    let heads = format!("30 0 31 {second} ");
    let row = format!("{heads}{bodies}");
    let row = format!("\0{row:<80}");
    let packed = stored(row.as_bytes());
    let stream = format!(
        "<< /Type /ObjStm /N 2 /First {} /Filter [/ASCIIHexDecode /FlateDecode] \
         /DecodeParms [null {parameters}] /Length {} >>\nstream\n{packed}>\nendstream",
        heads.len(),
        packed.len().saturating_add(1),
    );
    let plain = [
        (6, CONTENT),
        (16, "<< /Length 9 >>\nstream\n9 9 99 99\nendstream"),
    ];
    signed_with_a_stream(&page, &plain, &[30, 31], &stream)
}

/// Whether the comparison of `bytes` ended because its reader has no one answer.
fn is_not_read_one_way(bytes: &[u8]) -> bool {
    matches!(read_one_way(bytes), Err(NotComparable::NotReadOneWay))
}

/// **An object stream that holds its own parameters is not compared.** Object 30 is a member of
/// stream 50 and that stream's `/DecodeParms`, which are then reached through themselves and null
/// (§7.3.10). This reader answers so whichever member is asked for first; what the signer's showed
/// cannot be said (ADR 9959, ADR 10090). The update writes the parameters again as a certificate's,
/// which is where nothing but the store names them.
#[test]
fn an_object_stream_that_holds_its_own_parameters_is_not_compared() {
    let mut bytes = signed_with_parameters("30 0 R");
    let asked = |first: &[u32]| {
        let document = Document::open(bytes.clone()).expect("a valid file");
        for number in first {
            let _ = document.get(pdf_syntax::ObjectId::new(*number, 0));
        }
        document.get(pdf_syntax::ObjectId::new(31, 0))
    };
    assert_eq!(asked(&[]), asked(&[30]), "the order decides nothing");
    let store = [
        (30, "<< /Predictor 1 >>"),
        (1, STORED),
        (90, STORE),
        (
            91,
            "<< /Length 4 /DecodeParms 30 0 R >>\nstream\ncert\nendstream",
        ),
    ];
    under_a_table_stream(&mut bytes, &store, &[], "");
    assert!(is_not_read_one_way(&bytes));
}

/// **Nor is it where the update restates every member of the stream**, so that no object is left to
/// be read in both states and the change is ranked from the two documents themselves. The update
/// writes both members as this reader reads them in the signed file, which is a page that draws
/// object 16; a reader that follows the parameters shows object 6 there.
#[test]
fn a_stream_that_holds_its_own_parameters_is_not_ranked_from_either() {
    let restated = [(30, "<< /Predictor 12 /Columns 80 >>"), (31, "16 0 R")];
    let mut bytes = signed_with_parameters("30 0 R");
    under_a_table_stream(&mut bytes, &restated, &[], "");
    assert!(is_not_read_one_way(&bytes));

    // The same update of a stream that states its parameters itself is a changed page, and one that
    // writes the members again as they stood is no change.
    let direct = "<< /Predictor 12 /Columns 80 >>";
    let mut changed = signed_with_parameters(direct);
    under_a_table_stream(&mut changed, &restated, &[], "");
    let comparison = compared(changed);
    assert_eq!(comparison.changes().redefined.named(), [30, 31]);
    for level in LEVELS {
        refused(&comparison, level);
    }
    let mut honest = signed_with_parameters(direct);
    under_a_table_stream(&mut honest, &[restated[0], (31, "6 0 R")], &[], "");
    permitted(&compared(honest), Modification::None);
}

/// **What a window has read before says nothing about the two states.** Whatever the document at
/// hand was asked for before the comparison, the answer is the one a document that has read nothing
/// gives.
#[test]
fn what_was_read_before_decides_nothing() {
    for (parameters, is_compared) in [("30 0 R", false), ("<< /Predictor 12 /Columns 80 >>", true)]
    {
        let mut bytes = signed_with_parameters(parameters);
        under_a_table_stream(&mut bytes, &[(91, "null")], &[], "");
        for asked in [&[][..], &[30, 31], &[31, 30]] {
            let document = Document::open(bytes.clone()).expect("a valid file");
            for number in asked {
                let _ = document.get(pdf_syntax::ObjectId::new(*number, 0));
            }
            let read = Comparison::of(&only_signature(&document), &document);
            assert_eq!(read.is_ok(), is_compared, "{parameters} after {asked:?}");
        }
    }
}

/// **Nor does what a window could not decode** (`doc/questions/A1711`): the document at hand has spent
/// its allowance for refused streams on ones no part of the comparison reads, and the file is opened
/// again for it.
#[test]
fn a_spent_allowance_is_not_the_files_doing() {
    const BOUND: usize = 4096;
    // Forty runs of 128 bytes (§7.4.5) come to more than the bound.
    let data = "8141".repeat(40);
    let stream = format!(
        "<< /Filter [/ASCIIHexDecode /RunLengthDecode] /Length {} >>\nstream\n{data}>\nendstream",
        data.len().saturating_add(1)
    );
    let plain: Vec<(u32, &str)> = std::iter::once((6, CONTENT))
        .chain((10..20).map(|number| (number, stream.as_str())))
        .collect();
    let mut bytes = signed_with_a_stream(PAGE, &plain, &[], &packed(&[], ""));
    under_a_table_stream(&mut bytes, &[(91, "null")], &[], "");
    let limits = pdf_syntax::Limits {
        max_stream_len: BOUND,
        ..pdf_syntax::Limits::default()
    };
    let document = Document::open_with_limits(bytes, limits).expect("a valid file");
    for number in 10..20 {
        let object = document.get(pdf_syntax::ObjectId::new(number, 0));
        let stream = object.as_stream().expect("a stream");
        assert!(document.decoded_stream_data(stream).is_none());
    }
    assert!(document.refuses_to_decode(), "the premise: it is spent");
    let compared = Comparison::of(&only_signature(&document), &document);
    permitted(&compared.expect("one answer"), Modification::None);
}

/// **Objects written over one another are not read once each in both states** (ADR 10092): forty
/// strings no parenthesis closes, each of which runs over every one behind it to the end of the
/// file. Closed, they are forty objects nobody touched.
#[test]
fn objects_that_run_over_one_another_are_not_compared() {
    for (body, is_compared) in [("(", false), ("(a)", true)] {
        let plain: Vec<(u32, &str)> = std::iter::once((6, CONTENT))
            .chain((10..50).map(|number| (number, body)))
            .collect();
        let mut bytes = signed_with_a_stream(PAGE, &plain, &[], &packed(&[], ""));
        under_a_table_stream(&mut bytes, &[(91, "null")], &[], "");
        assert_eq!(read_one_way(&bytes).is_ok(), is_compared, "{body}");

        // The page names them and the update writes each again, so nothing puts the two readings
        // of one beside each other: the walk of the signed revision and the ranking read them.
        let names = references(10..50);
        let page = PAGE.replace(">>", &format!("/Kept [{names}] >>"));
        let signed = signed_with_a_stream(&page, &plain, &[], &packed(&[], ""));
        let restated: Vec<(u32, &str)> = (10..50).map(|number| (number, "(a)")).collect();
        let mut bytes = signed.clone();
        under_a_table_stream(&mut bytes, &restated, &[], "");
        let answer = read_one_way(&bytes);
        let is_refused = matches!(answer, Err(NotComparable::NotReadOneWay));
        assert_eq!(!is_refused, is_compared, "{body}, restated");

        let signed = Document::open(signed).expect("a valid file");
        let reached = super::super::reach::ways(&signed, &BTreeMap::from([(6, None)]));
        assert_eq!(reached.is_some(), is_compared, "{body}, walked");

        // Written by the update and named by nothing but it: only the current state reads them.
        let mut bytes = signed_with_a_stream(PAGE, &[(6, CONTENT)], &[], &packed(&[], ""));
        let catalog = CATALOG.replace("/Perms", &format!("/Kept [{names}] /Perms"));
        let added: Vec<(u32, &str)> = std::iter::once((1, catalog.as_str()))
            .chain((10..50).map(|number| (number, body)))
            .collect();
        under_a_table_stream(&mut bytes, &added, &[], "");
        assert_eq!(read_one_way(&bytes).is_ok(), is_compared, "{body}, added");

        // And by the walk of the current state alone, which nothing has read them for.
        let current = Document::open(bytes).expect("a valid file");
        let none = super::super::reach::Reached::default();
        let led_to =
            super::super::reach::still_reached(&current, &none, |_| true, std::iter::empty());
        assert_eq!(led_to.is_some(), is_compared, "{body}, led to");
    }
}

/// **Nor in a file held for its password** (§7.6.4), which is opened again by the key it was opened
/// by. Every string of the fixture reads as what the cipher makes of it, alike in both states.
#[test]
fn nor_are_they_under_a_password() {
    // Table 21's `/O` and `/U` for the password `reader`, by §7.6.4.4's algorithms 3 and 5.
    const LOCK: &str = "/ID [(0123456789abcdef) (0123456789abcdef)] /Encrypt << /Filter /Standard \
        /V 2 /R 3 /Length 128 /P -4 \
        /O <d92ff6ff09a94d6cda0243550bb3d9f2baa056376d82ade7ae574f6122ed296f> \
        /U <566d682e18dc0452ef5ac0c0adffb0e100000000000000000000000000000000> >>";
    for (body, is_compared) in [("(", false), ("(a)", true)] {
        let plain: Vec<(u32, &str)> = std::iter::once((6, CONTENT))
            .chain((10..50).map(|number| (number, body)))
            .collect();
        let open = signed_with_a_stream(PAGE, &plain, &[], &packed(&[], ""));
        let open = String::from_utf8(open).expect("ascii");
        let mut bytes = open
            .replace("/W [1 4 4]", &format!("/W [1 4 4] {LOCK}"))
            .into_bytes();
        fill_in_the_range(&mut bytes);
        under_a_table_stream(&mut bytes, &[(91, "null")], &[], LOCK);
        assert!(
            Document::open(bytes.clone()).is_err(),
            "the premise: it is locked"
        );
        let limits = pdf_syntax::Limits::default();
        let document = Document::open_with_password(bytes, limits, "reader").expect("the key");
        let read = Comparison::of(&only_signature(&document), &document);
        assert_eq!(read.is_ok(), is_compared, "{body}: {:?}", read.err());
    }
}

/// **An honest file stays below every one of those bounds**, read as dearly as this reader reads one:
/// from disk, where a window grows until it holds the object, by objects a little longer than a
/// window. The update writes every one of them again as it stood, and the document at hand has read
/// nothing before, or served a session that read all it holds, which came to more than the file.
#[test]
fn a_large_file_changed_in_many_places_is_compared() {
    // Past a window of 32 KiB, so that one is read through every smaller window first.
    let long = format!("[ {}]", "0 ".repeat(16_600));
    let changed: Vec<(u32, &str)> = (10..40).map(|number| (number, long.as_str())).collect();
    let mut plain = changed.clone();
    plain.push((6, CONTENT));
    let page = PAGE.replace(">>", &format!("/Kept [{}] >>", references(10..40)));
    let mut bytes = signed_with_a_stream(&page, &plain, &[], &packed(&[], ""));
    under_a_table_stream(&mut bytes, &changed, &[], "");

    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("large.pdf");
    std::fs::write(&path, &bytes).expect("room for it");
    for has_served in [false, true] {
        let on_disk = pdf_syntax::FileBytes::on_disk(&path).expect("it is there");
        let document = Document::open(on_disk).expect("a valid file");
        if has_served {
            for number in document.xref().object_numbers() {
                let _ = document.get(document.defined_id(number));
            }
            assert!(document.bytes_parsed() > bytes.len());
        }
        let comparison = Comparison::of(&only_signature(&document), &document);
        let comparison = comparison.expect("two comparable states");
        assert_eq!(comparison.changes().redefined.count(), 30);
        permitted(&comparison, Modification::None);
    }
}

/// **A stream named in every way there is does not end the walk**, though it is most of the file and
/// is entered once for each.
#[test]
fn a_stream_reached_in_every_way_is_walked() {
    let data = "0 g ".repeat(16_000);
    let stream = format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len());
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 10 0 R \
                /Annots [10 0 R] /Kids [10 0 R] >>";
    let catalog = CATALOG.replace(
        "/Perms",
        "/DSS 10 0 R /Kept << /Held 10 0 R /Resources 10 0 R /Popup 10 0 R /AcroForm 10 0 R >> \
         /Perms",
    );
    let mut bytes = signed_with_a_stream(page, &[(10, &stream)], &[], &packed(&[], ""));
    under_a_table_stream(&mut bytes, &[(1, &catalog)], &[], "");
    let document = Document::open(bytes).expect("a valid file");
    let reached = super::super::reach::ways(&document, &BTreeMap::from([(10, None)]));
    assert!(reached.is_some());
}

/// References to `numbers`.
fn references(numbers: std::ops::Range<u32>) -> String {
    numbers.fold(String::new(), |mut out, number| {
        let _ = write!(out, "{number} 0 R ");
        out
    })
}

/// **A tree whose one node states no `/Kids` leads to no page** (§7.7.3.2, Table 30), whatever it
/// counts: the reader finds the pages by a scan, and an appended one no table lists is among them.
#[test]
fn a_node_without_kids_is_no_page() {
    for (root, is_compared) in [
        ("<< /Type /Pages /Count 1 >>", false),
        ("<< /Type /Pages /Count 1 /Kids [3 0 R] >>", true),
    ] {
        let mut bytes = signed_file_over(CATALOG, root, SIGNATURE, &[]);
        bytes.extend_from_slice(b"70 0 obj\n<< /Type /Page /Contents 6 0 R /Bad ] >>\nendobj\n");
        update(&mut bytes, &[(91, "null")], &[], 1);
        assert_eq!(read_one_way(&bytes).is_ok(), is_compared, "{root}");
    }
}

/// **A Type 3 font's glyphs are drawn from the last damaged header of their object**, listed or
/// not (§9.6.4, Table 110): `Document::get` answers null for it before and after, and the appended
/// one shows each glyph as the other.
#[test]
fn a_damaged_object_stated_again_is_a_change_no_table_lists() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R \
                /Resources << /Font << /F 7 0 R >> >> >>";
    let signed = signed_with_page(
        CATALOG,
        page,
        &[
            "<< /Length 30 >>\nstream\nBT /F 9 Tf (ab) Tj ET         \nendstream",
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] \
             /FirstChar 97 /LastChar 98 /Widths [1 1] /CharProcs 8 0 R \
             /Encoding << /Differences [97 /a /b] >> >>",
            "<< /a 9 0 R /b 10 0 R /Bad ] >>",
            "<< /Length 19 >>\nstream\n1 0 d0 0 0 1 1 re f\nendstream",
            "<< /Length 19 >>\nstream\n1 0 d0 0 0 1 2 re f\nendstream",
        ],
    );
    assert!(compared(signed.clone()).changes().is_empty());
    let mut bytes = signed;
    bytes.extend_from_slice(b"8 0 obj\n<< /a 10 0 R /b 9 0 R /Bad ] >>\nendobj\n");
    refused_at_every_level(&bytes);
}

/// The signed file with an annotation (11) that runs a script (12) and a text field (13) whose value is an
/// object of its own (14), both of them members of object stream 50.
fn signed_with_members() -> Vec<u8> {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [11 0 R 13 0 R] >>";
    let link = "<< /Type /Annot /Subtype /Link /A 12 0 R /Rect [2 2 3 3] >>";
    let field = "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Town) /V 14 0 R /Rect [0 0 9 9] >>";
    let members = [(12, "<< /S /URI /URI (a) >>"), (14, "(Ada)")];
    let stream = packed(&members, "");
    signed_with_a_stream(page, &[(11, link), (13, field)], &[12, 14], &stream)
}

/// **Null is what an object is that an update wrote as null, and not one this reader could not read**
/// (review 3390 C03): a program that repairs the dictionary has the script it holds.
#[test]
fn an_object_an_update_wrote_unreadably_is_not_taken_away() {
    let script = "<< /S /JavaScript /JS (app.alert(1)) /Bad ] >>";
    for (number, first) in [
        (12, Modification::FormFillingAndAnnotation),
        (14, Modification::FormFilling),
    ] {
        // Damaged where it stands, and damaged in an object stream of the update.
        let mut plain = signed_with_members();
        under_a_table_stream(&mut plain, &[(number, script)], &[], "");
        refused_at_every_level(&plain);
        let mut in_a_stream = signed_with_members();
        let stream = packed(&[(number, script)], "");
        under_a_table_stream(
            &mut in_a_stream,
            &[(51, &stream)],
            &[(number, 2, 51, 0)],
            "",
        );
        refused_at_every_level(&in_a_stream);
        // Written as null in either way, or freed.
        let mut null = signed_with_members();
        under_a_table_stream(&mut null, &[(number, "null")], &[], "");
        let mut null_in_a_stream = signed_with_members();
        let stream = packed(&[(number, "null")], "");
        under_a_table_stream(
            &mut null_in_a_stream,
            &[(51, &stream)],
            &[(number, 2, 51, 0)],
            "",
        );
        let mut freed = signed_with_members();
        under_a_table_stream(&mut freed, &[], &[(number, 0, 0, 1)], "");
        for bytes in [null, null_in_a_stream, freed] {
            permitted(&compared(bytes), first);
        }
    }
    // What an annotation of the update names is no plain value where it cannot be read.
    let link = "<< /Type /Annot /Subtype /Link /A << /S /URI /URI (b) /IsMap 60 0 R >> \
                /Rect [2 2 3 3] >>";
    for (body, is_read) in [("true", true), ("<< /Bad ] >>", false)] {
        let mut bytes = signed_with_page(
            CATALOG,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>",
            &["<< /Type /Annot /Subtype /Link /Rect [2 2 3 3] >>"],
        );
        update(&mut bytes, &[(6, link), (60, body)], &[], 1);
        let comparison = compared(bytes);
        let level = Modification::FormFillingAndAnnotation;
        if is_read {
            permitted(&comparison, level);
        } else {
            refused_or_not_ranked(&comparison, level);
        }
    }
}

/// **An object the update wrote unreadably is not the signed one written again**, though this reader falls
/// back to that one, whose header is the last it can read: another program shows what the update wrote.
/// An entry that is some bytes off its own object leads to it all the same.
#[test]
fn a_signed_object_read_in_place_of_a_damaged_one_is_changed() {
    let page =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R /Annots [7 0 R] >>";
    let note = "<< /Type /Annot /Subtype /Text /Contents (Paid) /Rect [1 1 2 2] >>";
    let signed = || signed_with_page(CATALOG, page, &[CONTENT, note]);
    for (number, damaged) in [
        (
            3,
            page.replace("6 0 R", "8 0 R").replace(" >>", " /Bad ] >>"),
        ),
        (7, note.replace("Paid", "Owed").replace(" >>", " /Bad ] >>")),
    ] {
        let mut bytes = signed();
        update(&mut bytes, &[(number, &damaged)], &[], 1);
        refused_at_every_level(&bytes);
        // Nor is what an earlier update wrote, where a later one wrote it unreadably.
        let mut twice = signed();
        let whole = if number == 3 { page } else { note };
        update(&mut twice, &[(number, whole)], &[], 1);
        permitted(&compared(twice.clone()), Modification::None);
        update(&mut twice, &[(number, &damaged)], &[], 1);
        refused_at_every_level(&twice);
        // A later update that writes it whole is the one that counts.
        update(&mut bytes, &[(number, whole)], &[], 1);
        permitted(&compared(bytes), Modification::None);
    }
    let mut bytes = signed();
    update(&mut bytes, &[(7, note)], &[], 1);
    let mut text = String::from_utf8(bytes).expect("ascii");
    let at = text.rfind("7 0 obj").expect("the copy");
    text = text.replace(
        &format!("{at:010} 00000 n"),
        &format!("{:010} 00000 n", at + 3),
    );
    permitted(&compared(text.into_bytes()), Modification::None);
}

/// **Nor is one that is no dictionary.** A page's content is written again as an array that does not
/// parse and that names what the update draws, and the reader answers with an older array: the signed
/// one, or the one an update before wrote.
#[test]
fn an_older_array_or_string_read_in_place_of_a_damaged_one_is_changed() {
    let page =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 8 0 R /Annots [7 0 R] >>";
    let note = "<< /Type /Annot /Subtype /Text /Contents 9 0 R /Rect [1 1 2 2] >>";
    let signed = || signed_with_page(CATALOG, page, &[CONTENT, note, "[6 0 R]", "(Paid)"]);
    let other = "<< /Length 9 >>\nstream\n9 9 99 99\nendstream";
    for (number, whole, damaged) in [(8, "[6 0 R]", "[10 0 R >> ]"), (9, "(Paid)", ") (Owed)")] {
        let mut once = signed();
        update(&mut once, &[(number, damaged), (10, other)], &[], 1);
        refused_at_every_level(&once);
        let mut twice = signed();
        update(&mut twice, &[(number, whole)], &[], 1);
        permitted(&compared(twice.clone()), Modification::None);
        update(&mut twice, &[(number, damaged), (10, other)], &[], 1);
        refused_at_every_level(&twice);
        // The damaged one counts where its entry leads to it, whatever stands after it.
        let mut covered = signed();
        let hidden = format!("{damaged}\nendobj\n{number} 0 obj\n{whole}");
        update(&mut covered, &[(number, &hidden), (10, other)], &[], 1);
        refused_at_every_level(&covered);
        // A later update that writes it whole is the one that counts.
        update(&mut once, &[(number, whole)], &[], 1);
        permitted(&compared(once), Modification::None);
    }
}

/// **Nor are the members of an older object stream those of a damaged one**: the update's stream does
/// not parse, and the reader finds the signed stream of that number by its header.
#[test]
fn members_of_an_older_stream_read_in_place_of_a_damaged_one_are_changed() {
    let page =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R /Annots [7 0 R] >>";
    let note = "<< /Type /Annot /Subtype /Text /Contents (Paid) /Rect [1 1 2 2] >>";
    let signed = || signed_with_a_stream(page, &[(6, CONTENT)], &[7], &packed(&[(7, note)], ""));
    let owed = note.replace("Paid", "Owed");
    for (extra, body, is_read) in [
        ("", note, true),
        ("/Bad ]", note, false),
        ("/Bad ]", owed.as_str(), false),
        // It parses, and does not decode.
        ("/Filter /FlateDecode", owed.as_str(), false),
    ] {
        let mut bytes = signed();
        let stream = packed(&[(7, body)], extra);
        under_a_table_stream(&mut bytes, &[(50, &stream)], &[(7, 2, 50, 0)], "");
        if is_read {
            permitted(&compared(bytes), Modification::None);
        } else {
            refused_at_every_level(&bytes);
        }
    }
}

/// **What looks like a header in a string is no writing of its object** where the entry was only off.
#[test]
fn what_looks_like_a_header_after_an_object_is_no_newer_writing() {
    let page =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R /Annots [7 0 R] >>";
    let note = "<< /Type /Annot /Subtype /Text /Contents (see 7 0 obj [) /Rect [1 1 2 2] >>";
    let mut bytes = signed_with_page(CATALOG, page, &[CONTENT, note]);
    update(&mut bytes, &[(7, note)], &[], 1);
    let mut text = String::from_utf8(bytes).expect("ascii");
    let at = text.rfind("7 0 obj\n<< /Type").expect("the copy");
    text = text.replace(
        &format!("{at:010} 00000 n"),
        &format!("{:010} 00000 n", at + 3),
    );
    permitted(&compared(text.into_bytes()), Modification::None);
}

/// `bytes` with the newest entry of the last object that begins with `header` naming a place some
/// bytes past the last `to` instead.
fn led_past(bytes: Vec<u8>, header: &str, to: &str) -> Vec<u8> {
    let text = String::from_utf8(bytes).expect("ascii");
    let at = text.rfind(header).expect("the object");
    let near = text.rfind(to).expect("the place").saturating_add(3);
    text.replace(&format!("{at:010} 00000 n"), &format!("{near:010} 00000 n"))
        .into_bytes()
}

/// **Nor is one in a string that is itself the object, in a string of another object, or in a
/// comment** (ISO 32000-2 §7.3.4.2, §7.2.4): what is an object's header is the syntax's to say.
#[test]
fn what_looks_like_a_header_in_any_string_or_comment_is_no_writing() {
    let page =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R /Annots [7 0 R] >>";
    let note = "<< /Type /Annot /Subtype /Text /Contents 8 0 R /Rect [1 1 2 2] >>";
    let of_itself = "(see 8 0 obj [)";
    let of_the_note = "(see 7 0 obj [)";
    for (text, written, moved) in [
        (of_itself, vec![(8, of_itself)], "8 0 obj\n("),
        (
            of_the_note,
            vec![(7, note), (8, of_the_note)],
            "7 0 obj\n<<",
        ),
        // The string's object states no `endobj`, and the comment stands between two objects.
        (
            "(see it)",
            vec![(7, note), (60, "(see 7 0 obj [)\n61 0 obj\ntrue")],
            "7 0 obj\n<<",
        ),
        (
            "(see it)",
            vec![(7, note), (60, "true\nendobj\n% 7 0 obj [\n61 0 obj\ntrue")],
            "7 0 obj\n<<",
        ),
    ] {
        let mut bytes = signed_with_page(CATALOG, page, &[CONTENT, note, text]);
        update(&mut bytes, &written, &[], 1);
        permitted(&compared(led_past(bytes, moved, moved)), Modification::None);
    }
}

/// **What a string only seems to hold is a writing all the same.** A string that nothing closes holds
/// nothing of what stands after it, and an entry that leads into a string or a comment shows what stands
/// there to a program that looks for the header near it. Nor does what this reader repairs, or what is
/// itself in a stream or a comment, hide an object (ADR 10499).
#[test]
fn a_damaged_writing_after_an_open_string_or_where_the_entry_leads_is_a_change() {
    let page =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R /Annots [7 0 R] >>";
    let note = "<< /Type /Annot /Subtype /Text /Contents (Paid) /Rect [1 1 2 2] >>";
    let owed = "7 0 obj << /Type /Annot /Subtype /Text /Contents (Owed) /Rect [1 1 2 2] /Bad ] >>";
    let own = "7 0 obj\n<<";
    let cases = [
        (format!("(never closed\nendobj\n{owed}"), own),
        (format!("(see {owed} )"), "7 0 obj <<"),
        (
            format!("true\nendobj\n%{owed}\n61 0 obj\ntrue"),
            "7 0 obj <<",
        ),
        // An object with no value has not the next one's number for its value (§7.3.10).
        (owed.to_owned(), own),
        (format!("61 0 obj\n{owed}"), own),
        // What stands between these brackets is no hexadecimal digits (§7.3.4.3).
        (format!("<\nendobj\n{owed}"), own),
        (format!("[ <41\nendobj\n{owed}\nendobj\n> ]"), own),
        // A stream is an object of its own (§7.3.8.1).
        (
            format!("[ << >>\nstream\n\nendobj\n{owed}\nendobj\nendstream ]"),
            own,
        ),
        (
            format!("<< /A << >>\nstream\n\nendobj\n{owed}\nendobj\nendstream >>"),
            own,
        ),
        // A header in a stream's data or in a comment begins no object, so no string either.
        (
            format!(
                "<< /Length 10 >>\nstream\n61 0 obj (\nendstream\nendobj\n{owed}\nendobj\n%)\n\
                 62 0 obj\ntrue"
            ),
            own,
        ),
        (
            format!(
                "<< /Length 0 >>\nstream\n\nendstream\nendobj\n%61 0 obj (\n{owed}\nendobj\n%)\n\
                 62 0 obj\ntrue"
            ),
            own,
        ),
        // Nor one in a stream whose extent two readers may take otherwise.
        (
            format!(
                "<< /Length 10 /Length 0 >>\nstream\n61 0 obj (\nendstream\nendobj\n{owed}\nendobj\n\
                 %)\n62 0 obj\ntrue"
            ),
            own,
        ),
        (
            format!(
                "<< /Length 63 0 R >>\nstream\n61 0 obj (\nendstream\nendobj\n{owed}\nendobj\n%)\n\
                 62 0 obj\ntrue"
            ),
            own,
        ),
        // Nor one in a string of a trailer.
        (
            format!(
                "true\nendobj\ntrailer\n<< /A (\n61 0 obj [%) >>\n{owed}\nendobj\n%\n62 0 obj\ntrue"
            ),
            own,
        ),
    ];
    // Every case is asked, so that a failure names all that pass for no change.
    let let_through: Vec<String> = cases
        .into_iter()
        .filter(|(body, to)| {
            let mut bytes = signed_with_page(CATALOG, page, &[CONTENT, note]);
            update(&mut bytes, &[(7, note), (60, body)], &[], 1);
            let comparison = compared(led_past(bytes, own, to));
            LEVELS.into_iter().any(|level| {
                !matches!(
                    comparison.against(level),
                    Judgement::NotPermitted { .. } | Judgement::NotClassified { .. }
                )
            })
        })
        .map(|(body, _)| body)
        .collect();
    assert!(let_through.is_empty(), "{let_through:#?}");
}

/// **An entry some bytes off leads to the writing nearest to it**, readable or not, and one that leads
/// nowhere near the updates does not take away what they wrote (ADR 10499). This reader takes the last
/// writing it can read, and another may take either.
#[test]
fn a_writing_the_entry_leads_nearer_to_is_a_change_and_so_is_one_with_an_entry_elsewhere() {
    let page =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R /Annots [7 0 R] >>";
    let note = "<< /Type /Annot /Subtype /Text /Contents (Paid) /Rect [1 1 2 2] >>";
    let owed = "<< /Type /Annot /Subtype /Text /Contents (Owed) /Rect [1 1 2 2] >>";
    let damaged = owed.replace(">>", "/Bad ] >>");
    let after_another = |body: &str| format!("true\nendobj\n7 0 obj {body}");
    // Where the update's entry for object 7 leads: past the start of its own header, past the other's, or
    // into the signed bytes.
    let (own, other, signed) = (Some("7 0 obj\n<<"), Some("7 0 obj <<"), None);
    let cases = [
        (
            vec![(60, after_another(&damaged)), (7, note.to_owned())],
            other,
            false,
        ),
        (
            vec![(60, after_another(owed)), (7, note.to_owned())],
            other,
            false,
        ),
        (
            vec![(7, note.to_owned()), (60, after_another(&damaged))],
            signed,
            false,
        ),
        (vec![(7, damaged.clone())], signed, false),
        // A comment is white-space between any two tokens (§7.2.4), a header's among them.
        (
            vec![
                (7, note.to_owned()),
                (60, format!("true\nendobj\n7 %9\n0 obj {damaged}")),
            ],
            own,
            false,
        ),
        (
            vec![
                (7, note.to_owned()),
                (60, format!("true\nendobj\n7 0 % %\r%\nobj {damaged}")),
            ],
            own,
            false,
        ),
        (
            vec![
                (7, note.to_owned()),
                (
                    60,
                    "true\nendobj\n% 7 0 %\n61 0 obj (7 %\n0 obj)".to_owned(),
                ),
            ],
            own,
            true,
        ),
        (vec![(7, note.to_owned())], signed, true),
        (
            vec![(60, after_another(note)), (7, note.to_owned())],
            own,
            true,
        ),
    ];
    let wrong: Vec<_> = cases
        .into_iter()
        .filter(|(written, to, is_unchanged)| {
            let mut bytes = signed_with_page(CATALOG, page, &[CONTENT, note]);
            let written: Vec<(u32, &str)> = written
                .iter()
                .map(|(number, body)| (*number, body.as_str()))
                .collect();
            update(&mut bytes, &written, &[], 1);
            let bytes = if let Some(to) = to {
                led_past(bytes, "7 0 obj\n<<", to)
            } else {
                let text = String::from_utf8(bytes).expect("ascii");
                let at = text.rfind("7 0 obj\n<<").expect("the object");
                text.replace(&format!("{at:010} 00000 n"), "0000000003 00000 n")
                    .into_bytes()
            };
            let comparison = compared(bytes);
            LEVELS.into_iter().any(|level| {
                let is_said = matches!(
                    comparison.against(level),
                    Judgement::NotPermitted { .. } | Judgement::NotClassified { .. }
                );
                is_said == *is_unchanged
            })
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The signed bytes end in a comment, `%%EOF`, and it goes on to the end of its line (§7.2.4): what an
/// update writes there begins no object, and hides none.
#[test]
fn a_header_in_the_comment_the_signed_bytes_end_in_hides_nothing() {
    let page =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R /Annots [7 0 R] >>";
    let note = "<< /Type /Annot /Subtype /Text /Contents (Paid) /Rect [1 1 2 2] >>";
    let owed = "7 0 obj << /Type /Annot /Subtype /Text /Contents (Owed) /Rect [1 1 2 2] /Bad ] >>";
    for (is_damaged, body) in [
        (true, format!("true\nendobj\n{owed}")),
        (false, "true".to_owned()),
    ] {
        let mut bytes = signed_with_page(CATALOG, page, &[CONTENT, note]);
        // The line the signature covers has no end of its own.
        assert_eq!(bytes.pop(), Some(b'\n'));
        fill_in_the_range(&mut bytes);
        bytes.extend_from_slice(b" 61 0 obj (\n");
        let body = format!("{body}\nendobj\n%)\n62 0 obj\ntrue");
        update(&mut bytes, &[(7, note), (60, &body)], &[], 1);
        let bytes = led_past(bytes, "7 0 obj\n<<", "7 0 obj\n<<");
        if is_damaged {
            refused_at_every_level(&bytes);
        } else {
            permitted(&compared(bytes), Modification::None);
        }
    }
}

/// Whether some level lets what changed in `bytes` pass.
fn is_let_through(bytes: Vec<u8>) -> bool {
    let comparison = compared(bytes);
    LEVELS.into_iter().any(|level| {
        !matches!(
            comparison.against(level),
            Judgement::NotPermitted { .. } | Judgement::NotClassified { .. }
        )
    })
}

/// A page with an annotation (7), and that annotation as it was signed and as another person would have it.
const NOTED: &str =
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 6 0 R /Annots [7 0 R] >>";
const PAID: &str = "<< /Type /Annot /Subtype /Text /Contents (Paid) /Rect [1 1 2 2] >>";
const OWED: &str = "<< /Type /Annot /Subtype /Text /Contents (Owed) /Rect [1 1 2 2] >>";

/// **Wherever the updates may have written an object after the one found, the one found is not shown to be
/// what they say** (review 3454 C01 to C04): readable and stepped over, in an object stream no table names,
/// under a header spelled as only some readers take it, or in a comment of the object found. What the syntax
/// has inside something else is no writing, and the twin of each row that says so is no change.
#[test]
fn a_later_place_that_may_be_the_object_is_a_change_wherever_it_stands() {
    let own = "7 0 obj\n<<";
    let damaged = OWED.replace(" >>", " /Bad ] >>");
    let after = |header: &str, body: &str| format!("true\nendobj\n{header} {body}");
    let cases = [
        // C01: a stream that lies about its length, or states none, is stepped over with what is in it.
        (
            format!(
                "<< /Length 0 >>\nstream\nendobj\n7 0 obj {OWED}\nendobj\n61 0 obj\n<< /Length 0 >>\n\
                 stream\n\nendstream"
            ),
            false,
        ),
        (
            format!(
                "<< /Length {} >>\nstream\n7 0 obj {OWED}\nendobj\n\nendstream",
                OWED.len() + 16
            ),
            true,
        ),
        (
            format!(
                "<< /Length {} >>\nstream\n7 0 obj {damaged}\nendobj\n\nendstream",
                damaged.len() + 16
            ),
            true,
        ),
        // C02: an object stream that no table names, whole, undecodable, or not parsed at all.
        (packed(&[(7, OWED)], ""), false),
        (packed(&[(8, OWED)], ""), true),
        (packed(&[(8, OWED)], "/Filter /FlateDecode"), false),
        (packed(&[(8, OWED)], "/Bad ]"), false),
        (packed(&[(8, OWED)], "").replace("/ObjStm", "61 0 R"), false),
        // C03: this reader's parser takes each of these for object 7 at generation 0.
        (after("7 4294967296 obj", &damaged), false),
        (after("7 +0 obj", &damaged), false),
        (after("7 -0 obj", &damaged), false),
        (after("7 0 obj", "true"), false),
        (after("8 0 obj", "[ >> ]"), true),
        // Past any number an object can have, and a program that cuts it to 32 bits has 7.
        (after("4294967303 0 obj", OWED), false),
        // C08: an honest stream before the string hides nothing of it, and one that lies does.
        (
            "<< /Length 3 >>\nstream\nabc\nendstream\nendobj\n61 0 obj\n(see 7 0 obj [)".to_owned(),
            true,
        ),
        (
            format!(
                "<< /Length 9 >>\nstream\n61 0 obj (\nendstream\nendobj\n7 0 obj {damaged}\nendobj\n\
                 %)\n62 0 obj\ntrue"
            ),
            false,
        ),
        (
            format!(
                "<< /Length 7 >>\nstream\n61 0 obj (\nendstream\nendobj\n7 0 obj {damaged}\nendobj\n\
                 %)\n62 0 obj\ntrue"
            ),
            false,
        ),
        // Found by the scan after a letter.
        (after("x7 0 obj", &damaged), false),
    ];
    let wrong: Vec<_> = cases
        .into_iter()
        .filter(|(body, is_unchanged)| {
            let mut bytes = signed_with_page(CATALOG, NOTED, &[CONTENT, PAID]);
            update(&mut bytes, &[(7, PAID), (60, body)], &[], 1);
            is_let_through(led_past(bytes, own, own)) != *is_unchanged
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// **A comment is compared with nothing** (review 3454 C04): one in the object found, where the entry leads
/// to what stands in it; and one that this reader found the object in, with another before it.
#[test]
fn what_stands_in_a_comment_beside_the_object_was_not_compared() {
    let own = "7 0 obj\n<<";
    let damaged = OWED.replace(" >>", " /Bad ] >>");
    let mut bytes = signed_with_page(CATALOG, NOTED, &[CONTENT, PAID]);
    let commented = format!("%7 0 obj {damaged}\n{PAID}");
    update(&mut bytes, &[(7, &commented)], &[], 1);
    let in_the_object = is_let_through(led_past(bytes, "7 0 obj\n%7", "7 0 obj <<"));

    let mut bytes = signed_with_page(CATALOG, NOTED, &[CONTENT, PAID]);
    let hidden = format!("true\nendobj\n%7 0 obj {PAID}");
    update(&mut bytes, &[(7, OWED), (60, &hidden)], &[], 1);
    let around_it = is_let_through(led_past(bytes, own, "7 0 obj <<"));
    assert_eq!((in_the_object, around_it), (false, false));
}

/// **An entry that was wrong when the file was signed leads nowhere in either state**, so what an update
/// writes without an entry of its own is what a program finds (review 3454 C05).
#[test]
fn a_later_writing_of_an_object_signed_off_its_entry_is_a_change() {
    let damaged = OWED.replace(" >>", " /Bad ] >>");
    // Off its own header, and an object that did not parse when it was signed.
    for (note, is_off) in [(PAID, true), ("[ (Paid) >> ]", false), (PAID, false)] {
        for (body, is_a_writing) in [
            ("true".to_owned(), false),
            (format!("true\nendobj\n7 0 obj {damaged}"), true),
            ("true\nendobj\n8 0 obj [ >> ]".to_owned(), false),
            (packed(&[(7, OWED)], ""), true),
        ] {
            let mut bytes = signed_with_page(CATALOG, NOTED, &[CONTENT, note]);
            if is_off {
                bytes = led_past(bytes, "7 0 obj\n<<", "7 0 obj\n<<");
            }
            update(&mut bytes, &[(60, &body)], &[], 1);
            // Where the entry was right and led to an object, every program goes by it.
            let is_unchanged = !is_a_writing || !is_off && note == PAID;
            assert_eq!(
                is_let_through(bytes),
                is_unchanged,
                "{note} {is_off} {body}"
            );
        }
    }
}

/// **The members of an object stream found away from its entry are looked for beside it**, whether the
/// update moved the stream or its entry was wrong when the file was signed.
#[test]
fn a_later_writing_of_a_member_of_a_stream_off_its_entry_is_a_change() {
    let own = packed(&[(7, PAID)], "");
    for (body, is_unchanged) in [
        ("true".to_owned(), true),
        (packed(&[(7, OWED)], ""), false),
        (packed(&[(8, OWED)], ""), true),
        (format!("true\nendobj\n7 0 obj {OWED}"), false),
    ] {
        for is_moved in [false, true] {
            let mut bytes = signed_with_a_stream(NOTED, &[(6, CONTENT)], &[7], &own);
            if is_moved {
                under_a_table_stream(&mut bytes, &[(50, &own)], &[(7, 2, 50, 0)], "");
            }
            let text = String::from_utf8(bytes).expect("ascii");
            let at = text.rfind("50 0 obj").expect("the stream");
            let off = format!("01{:08x}", at.saturating_add(3));
            let mut bytes = text.replace(&format!("01{at:08x}"), &off).into_bytes();
            under_a_table_stream(&mut bytes, &[(70, &body)], &[], "");
            assert_eq!(is_let_through(bytes), is_unchanged, "{body} {is_moved}");
        }
    }
}

/// Those of `rows` that are told otherwise than they say: a name, a file, and whether some level lets it pass.
fn told_otherwise<'a>(
    rows: impl IntoIterator<Item = (&'a str, Vec<u8>, bool)>,
) -> Vec<(&'a str, bool)> {
    rows.into_iter()
        .filter(|(_, bytes, is_unchanged)| is_let_through(bytes.clone()) != *is_unchanged)
        .map(|(name, _, is_unchanged)| (name, is_unchanged))
        .collect()
}

/// The signed page, its note [`PAID`], with `ahead` written after the signed bytes and `objects` after that.
/// The second is where `ahead` begins.
fn written_behind(ahead: &str, objects: &[(u32, &str)]) -> (Vec<u8>, usize) {
    let mut bytes = signed_with_page(CATALOG, NOTED, &[CONTENT, PAID]);
    let start = bytes.len();
    bytes.extend_from_slice(ahead.as_bytes());
    update(&mut bytes, objects, &[], 1);
    (bytes, start)
}

/// `bytes` with the entry of the last object 7 leading to `place`.
fn led_to(bytes: Vec<u8>, place: usize) -> Vec<u8> {
    let text = String::from_utf8(bytes).expect("ascii");
    let at = text.rfind("7 0 obj\n<<").expect("the object");
    text.replace(
        &format!("{at:010} 00000 n"),
        &format!("{place:010} 00000 n"),
    )
    .into_bytes()
}

/// **An entry the update's own table states and this reader does not read, or reads one of two of, is no
/// entry that agrees with the signed one** (ISO 32000-2 §7.5.4, review 3455 C01): another program takes
/// the object from the other. The two may lead to two writings that were both signed.
#[test]
fn an_entry_an_update_stated_and_nobody_read_is_a_change() {
    let update_with = |table: fn(usize, usize, usize) -> String| {
        let mut bytes = signed_with_page(CATALOG, NOTED, &[CONTENT, PAID]);
        let previous = newest(&bytes);
        let signed = place(&bytes, "7 0 obj");
        let paid = bytes.len();
        bytes.extend_from_slice(format!("7 0 obj\n{PAID}\nendobj\n").as_bytes());
        let owed = bytes.len();
        bytes.extend_from_slice(format!("7 0 obj\n{OWED}\nendobj\n").as_bytes());
        let table_at = bytes.len();
        let table = table(paid, owed, signed);
        bytes.extend_from_slice(
            format!(
                "xref\n{table}trailer\n<< /Size 8 /Root 1 0 R /Prev {previous} >>\nstartxref\n\
                 {table_at}\n%%EOF\n"
            )
            .as_bytes(),
        );
        bytes
    };
    let rows = [
        (
            "neither n nor f",
            update_with(|_, owed, _| format!("7 1\n{owed:010} 00000 x \n")),
            false,
        ),
        (
            "twice, the other last",
            update_with(|paid, owed, _| {
                format!("7 1\n{paid:010} 00000 n \n7 1\n{owed:010} 00000 n \n")
            }),
            false,
        ),
        (
            "twice, the other first",
            update_with(|paid, owed, _| {
                format!("7 1\n{owed:010} 00000 n \n7 1\n{paid:010} 00000 n \n")
            }),
            false,
        ),
        (
            "in use and free",
            update_with(|_, _, signed| {
                format!("7 1\n{signed:010} 00000 n \n7 1\n0000000000 00001 f \n")
            }),
            false,
        ),
        (
            "twice the same",
            update_with(|_, _, signed| {
                format!("7 1\n{signed:010} 00000 n \n7 1\n{signed:010} 00000 n \n")
            }),
            true,
        ),
    ];
    assert_eq!(told_otherwise(rows), []);
}

/// **An entry leads to an object where the object's own number begins, and nowhere before it** (§7.5.4,
/// review 3455 C02 and C03). A program that looks for the header about the entry finds what stands in
/// the comment there. An entry an end of line early, as many honest files have it, is by itself no change.
#[test]
fn an_entry_that_leads_ahead_of_the_header_is_not_at_it() {
    let damaged = OWED.replace(" >>", " /Bad ] >>");
    let commented = format!("%7 0 obj {OWED} endobj\n");
    let hidden_behind = format!("true\nendobj\n7 0 obj {damaged}");
    let (in_a_comment, start) = written_behind(&commented, &[(7, PAID)]);
    let (twice, after) = written_behind("\n", &[(7, PAID), (60, &hidden_behind)]);
    let (once, _) = written_behind("\n", &[(7, PAID), (60, "true")]);
    let rows = [
        ("to a comment", led_to(in_a_comment.clone(), start), false),
        (
            "into the signed bytes",
            led_to(in_a_comment, start.saturating_sub(3)),
            false,
        ),
        (
            "a line end early, and another after",
            led_to(twice, after),
            false,
        ),
        ("a line end early", led_to(once, after), true),
    ];
    assert_eq!(told_otherwise(rows), []);
}

/// The same of an object no table moved: its entry led to the line end before it when it was signed.
#[test]
fn a_later_writing_of_an_object_signed_a_line_end_after_its_entry_is_a_change() {
    let hidden_behind = format!("true\nendobj\n7 0 obj {OWED}");
    for (body, is_unchanged) in [("true", true), (hidden_behind.as_str(), false)] {
        let bytes = signed_with_page(CATALOG, NOTED, &[CONTENT, PAID]);
        let at = place(&bytes, "7 0 obj");
        let mut bytes = led_to(bytes, at.saturating_sub(1));
        update(&mut bytes, &[(60, body)], &[], 1);
        assert_eq!(is_let_through(bytes), is_unchanged, "{body}");
    }
}

/// **What does not parse has no known end, and what stands where no value may stand hides nothing** (§7.3.10,
/// §7.5.3, review 3455 C04, C05 and C08).
#[test]
fn a_place_leaves_the_list_only_by_the_syntax_of_a_sound_object() {
    let own = "7 0 obj\n<<";
    let damaged = OWED.replace(" >>", " /Bad ] >>");
    let after = |body: &str, is_unchanged: bool| {
        let mut bytes = signed_with_page(CATALOG, NOTED, &[CONTENT, PAID]);
        update(&mut bytes, &[(7, PAID), (60, body)], &[], 1);
        (led_past(bytes, own, own), is_unchanged)
    };
    let named = |name, (bytes, is_unchanged)| (name, bytes, is_unchanged);
    let rows = [
        named(
            "a string between two objects",
            after(
                &format!("true\nendobj\n(\n7 0 obj {damaged}\nendobj\n)\n62 0 obj\ntrue"),
                false,
            ),
        ),
        named(
            "a second value",
            after(&format!("true (\n7 0 obj {damaged}\nendobj\n)"), false),
        ),
        named(
            "two numbers and a string",
            after(&format!("8 0 (\n7 0 obj {damaged}\nendobj\n)"), false),
        ),
        named(
            "a reference",
            after("8 0 R\nendobj\n61 0 obj\n(see 7 0 obj [)", true),
        ),
        named(
            "a header in a damaged object stream",
            after(
                &packed(&[(7, OWED)], "/Bad ] /S (8 0 obj null endobj)"),
                false,
            ),
        ),
        named(
            "a token ahead of the data",
            after(
                &packed(&[(7, OWED)], "").replace(">>\nstream", ">> 0\nstream"),
                false,
            ),
        ),
    ];
    assert_eq!(told_otherwise(rows), []);
}

/// **A place that may be any object's counts before the object found too, where the entry leads to it** (review
/// 3455 C08); and an entry leads to a header however long the comment in it is.
#[test]
fn an_entry_leads_to_a_header_a_comment_parts() {
    let damaged = OWED.replace(" >>", " /Bad ] >>");
    let apart = format!("true\nendobj\n7 %9\n0 obj {damaged}");
    let long = format!("7 %{}\n0 obj {damaged}\nendobj\n", "9".repeat(400));
    let (first, _) = written_behind("", &[(60, &apart), (7, PAID)]);
    let to_the_first = place(&first, "7 %9");
    let (second, start) = written_behind(&long, &[(7, PAID)]);
    let rows = [
        ("a short one", led_to(first, to_the_first), false),
        ("a long one", led_to(second, start), false),
    ];
    assert_eq!(told_otherwise(rows), []);
}

/// `data` with as many mebibytes of spaces after them as `spaces`, and the filters it is under.
fn with_spaces(data: &str, spaces: usize) -> (String, &'static str) {
    // §7.4.5: a length up to 127 copies one byte more than it says, and 129 repeats the next byte 128 times.
    let mut encoded = vec![u8::try_from(data.len().strict_sub(1)).expect("one run")];
    encoded.extend_from_slice(data.as_bytes());
    encoded.extend([129, b' '].repeat(spaces.strict_mul(8192)));
    encoded.push(128);
    let mut digits = encoded.iter().fold(String::new(), |mut digits, byte| {
        let _ = write!(digits, "{byte:02x}");
        digits
    });
    digits.push('>');
    (digits, "/Filter [/ASCIIHexDecode /RunLengthDecode]")
}

/// **What is decoded to say which objects the streams of an update hold is bounded, and a stream past the bound
/// may hold any object** (review 3455 C08): one that decodes to more than the bound, and each after one that was not read, for which nothing is decoded again.
#[test]
fn a_stream_past_what_is_decoded_may_hold_any_object() {
    let holding = |spaces: usize| {
        let (data, filter) = with_spaces("8 0 true", spaces);
        format!(
            "<< /Type /ObjStm /N 1 /First 4 /Length {} {filter} >>\nstream\n{data}\nendstream",
            data.len()
        )
    };
    let own = "7 0 obj\n<<";
    let row = |name, objects: &[(u32, &str)], is_unchanged| {
        let (bytes, _) = written_behind("", objects);
        (name, led_past(bytes, own, own), is_unchanged)
    };
    let unread = packed(&[(8, "true")], "/Filter /FlateDecode");
    let rows = [
        row("a small one", &[(7, PAID), (61, &holding(1))], true),
        row("a large one", &[(7, PAID), (61, &holding(20))], false),
        row(
            "one that is not read, ahead of the object",
            &[(60, &unread), (7, PAID)],
            true,
        ),
        row(
            "and one behind it",
            &[(60, &unread), (7, PAID), (61, &holding(1))],
            false,
        ),
    ];
    assert_eq!(told_otherwise(rows), []);
}

/// **A member its stream does not hold was signed as nothing**, and a writing of it in an update without an entry
/// is what a program that looks for it finds (§7.5.7, review 3455 C06).
#[test]
fn a_later_writing_of_a_member_the_signed_stream_lacks_is_a_change() {
    let written = format!("true\nendobj\n7 0 obj {OWED}");
    for entries in ["", "/Filter /FlateDecode"] {
        for (body, is_unchanged) in [("true", true), (written.as_str(), false)] {
            let own = packed(&[(8, PAID)], entries);
            let mut bytes = signed_with_a_stream(NOTED, &[(6, CONTENT)], &[7], &own);
            under_a_table_stream(&mut bytes, &[(70, body)], &[], "");
            assert_eq!(is_let_through(bytes), is_unchanged, "{entries} {body}");
        }
    }
}

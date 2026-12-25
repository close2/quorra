//! ISO 32000-2 §7.5.6's update handed over as the section alone (ADR 10158).
//!
//! §7.5.6: "changes shall be appended to the end of the file, leaving its original contents
//! intact", so what a save adds is the section and what it is added to is the file somebody
//! already holds open. These tests hold the two halves to the whole file the same edit wrote before
//! a section could be asked for: each digest below was taken from the writer that built the file
//! whole, over a fixture this file makes.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and its offsets \
              are small sums of its own lengths"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::write::{Appended, UpdateError, incremental_update_extending, update_section};
use pdf_syntax::{Document, FileBytes, Standing};
use sha2::Digest as _;

/// The objects every fixture holds, by number from 1.
const OBJECTS: [&str; 4] = [
    "<< /Type /Catalog /Pages 2 0 R /Marked (no) >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>",
    "<< /Length 0 >>\nstream\n\nendstream",
];

/// How a fixture ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    /// §7.5.4's table.
    Table,
    /// §7.5.8's stream.
    Stream,
    /// §7.5.8.4's table with an `/XRefStm`.
    Hybrid,
}

/// A one-page document whose offsets count from its header, `before` bytes in front of it.
fn document(before: &str, section: Section, end: &str) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(OBJECTS) {
        offsets.push(out.len());
        out.extend_from_slice(format!("{number} 0 obj\n{object}\nendobj\n").as_bytes());
    }
    let stream_at = out.len();
    if section != Section::Table {
        let mut rows = Vec::new();
        for offset in offsets.iter().chain([&stream_at]) {
            rows.push(1_u8);
            rows.extend_from_slice(&u32::try_from(*offset).expect("small").to_be_bytes());
            rows.extend_from_slice(&[0, 0]);
        }
        out.extend_from_slice(
            format!(
                "5 0 obj\n<< /Type /XRef /Size 6 /Index [1 5] /W [1 4 2] /Root 1 0 R \
                 /ID [<0102> <0304>] /Length {} >>\nstream\n",
                rows.len()
            )
            .as_bytes(),
        );
        out.extend_from_slice(&rows);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    }
    let mut start = stream_at;
    if section != Section::Stream {
        start = out.len();
        let mut table = String::from("xref\n0 5\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(table, "{offset:010} 00000 n ");
        }
        let also = if section == Section::Hybrid {
            format!(" /XRefStm {stream_at}")
        } else {
            String::new()
        };
        let _ = writeln!(
            table,
            "trailer\n<< /Size 6 /Root 1 0 R /ID [<0102> <0304>]{also} >>"
        );
        out.extend_from_slice(table.as_bytes());
    }
    out.extend_from_slice(format!("startxref\n{start}\n%%EOF{end}").as_bytes());
    let mut file = before.as_bytes().to_vec();
    file.extend_from_slice(&out);
    file
}

/// The catalog with `/Marked` changed to `value`.
fn marked(document: &Document, value: &str) -> BTreeMap<ObjectId, Object> {
    let mut catalog = document.catalog().expect("the fixture states a /Root");
    catalog.insert(
        Name::new(&b"Marked"[..]),
        Object::String(value.as_bytes().to_vec().into()),
    );
    BTreeMap::from([(object(1), Object::Dictionary(catalog))])
}

/// The object numbered `number`, of generation 0.
fn object(number: u32) -> ObjectId {
    ObjectId {
        number,
        generation: 0,
    }
}

/// `bytes`' SHA-256, as hexadecimal digits.
fn digest(bytes: &[u8]) -> String {
    sha2::Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

/// Each fixture by name, with the digest of the file `edited` makes of it as the writer of whole
/// files wrote it.
fn fixtures() -> Vec<(&'static str, Vec<u8>, &'static str)> {
    use Section::{Hybrid, Stream, Table};
    vec![
        (
            "a table",
            document("", Table, "\n"),
            "32fafe309d52b3dca9a68a7a0fbac0e617ccb398a364518eb38e2defe4ae64c3",
        ),
        (
            "a stream",
            document("", Stream, "\n"),
            "2a2c3b48b984c66afaec6911c305175d98a6308cc8bee7a6befe481fee5076d5",
        ),
        (
            "a hybrid file",
            document("", Hybrid, "\n"),
            "a03edba34285e2263b7ec879131ab3fab9f4bcc347aebe97be35c7bf895985b4",
        ),
        (
            "bytes before the header",
            document("junk of a mail\n", Table, "\n"),
            "4797d398f56588052ffbf22c27af0f3b0f831504bf1570e11378a1e1fde4a09f",
        ),
        (
            "bytes before a stream's header",
            document("junk\n", Stream, "\n"),
            "87b8a68471c62dce4ba00fbba5673ae25f32316398b747ae3cdb3c8b6948f0b1",
        ),
        (
            "no line break at the end",
            document("", Table, ""),
            "32fafe309d52b3dca9a68a7a0fbac0e617ccb398a364518eb38e2defe4ae64c3",
        ),
        (
            "a carriage return at the end",
            document("", Table, "\r"),
            "31ab3cf54fbe48a02311f5ca384c1583ac3d50215a1d5223e56d1fcd64345a9e",
        ),
    ]
}

/// `bytes` as a file on disk of this test's own, opened. Written an hour ago by its own record, so
/// that a later write cannot fall in the same tick of the file system's clock.
fn on_disk(name: &str, bytes: &[u8]) -> (PathBuf, FileBytes) {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "appended-update-{}.pdf",
        name.replace([' ', '\''], "-")
    ));
    std::fs::write(&path, bytes).expect("the fixture is written");
    dated_an_hour_ago(&path);
    let opened = FileBytes::on_disk(&path).expect("opens");
    (path, opened)
}

/// Puts the file's time of writing back an hour.
fn dated_an_hour_ago(path: &std::path::Path) {
    let then = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(then))
        .expect("dated");
}

/// The update every test here writes: the catalog replaced and the page's content freed.
fn update_of(document: &Document) -> Appended {
    update_section(
        document,
        &marked(document, "yes"),
        &[object(4)],
        &Dictionary::new(),
    )
    .expect("an update")
}

/// Whichever form the file's own section takes, wherever its header stands and however it ends,
/// the section after a copy of the file is the file the writer of whole files made, to the last
/// byte; and the update of that file, a second save, is so too.
#[test]
fn a_section_after_the_file_is_the_file_written_whole() {
    for (name, source, whole_was) in fixtures() {
        let (path, original) = on_disk(name, &source);
        let document = Document::open(original.clone()).expect("opens");
        assert!(!document.was_recovered(), "{name}");
        let whole = incremental_update_extending(
            &document,
            &marked(&document, "yes"),
            &[object(4)],
            &Dictionary::new(),
        )
        .expect("an update");
        assert_eq!(digest(&whole), whole_was, "{name}");

        let update = update_of(&document);
        assert_eq!(update.prefix.length, source.len(), "{name}");
        let mut copied = Vec::new();
        update.prefix.copy(&original, &mut copied).expect("copied");
        assert_eq!(copied, source, "{name}");
        copied.extend_from_slice(&update.section);
        assert_eq!(copied, whole, "{name}");

        // Again, over what the first save wrote.
        let (second_path, second) = on_disk(&format!("{name} again"), &whole);
        let document = Document::open(second.clone()).expect("opens");
        assert!(!document.was_recovered(), "{name}");
        let again = update_of(&document);
        let mut copied = Vec::new();
        again.prefix.copy(&second, &mut copied).expect("copied");
        copied.extend_from_slice(&again.section);
        let in_memory = Document::open(whole).expect("opens");
        assert_eq!(
            copied,
            incremental_update_extending(
                &in_memory,
                &marked(&in_memory, "yes"),
                &[object(4)],
                &Dictionary::new(),
            )
            .expect("an update"),
            "{name}"
        );
        for path in [path, second_path] {
            std::fs::remove_file(path).expect("this test's own file");
        }
    }
}

/// §7.5.4: an `xref` line is followed by "one or more cross-reference subsections", so an update of
/// nothing appends nothing, and the file is still copied (ADR 4021).
#[test]
fn an_update_of_nothing_is_an_empty_section() {
    let document = Document::open(document("", Section::Table, "")).expect("opens");
    let update = update_section(&document, &BTreeMap::new(), &[], &Dictionary::new())
        .expect("nothing to refuse");
    assert_eq!(update.section, b"");
    assert_eq!(update.prefix.length, document.bytes().len());
}

/// A file that gives fewer bytes than it was opened with is no whole file to append to, and the
/// writer says so rather than stating offsets past its end.
#[test]
fn a_file_shorter_than_it_was_opened_as_takes_no_update() {
    let source = document("", Section::Table, "\n");
    let (path, _) = on_disk("cut short", &source);
    let stated = source.len() + 16;
    let handle = std::fs::File::open(&path).expect("opens");
    let document = FileBytes::from_handle(handle, u64::try_from(stated).expect("small"))
        .map(|bytes| Document::open(bytes).expect("opens"))
        .expect("held");
    let refused = update_section(
        &document,
        &marked(&document, "yes"),
        &[],
        &Dictionary::new(),
    )
    .expect_err("there is no whole file");
    assert_eq!(
        refused,
        UpdateError::CutShort {
            length: stated,
            read: source.len()
        }
    );
    std::fs::remove_file(path).expect("this test's own file");
}

/// What says that a file on disk is still the one that was opened, asked of each way it can stop
/// being so.
#[test]
fn a_file_written_to_since_it_was_opened_is_told_apart() {
    let source = document("", Section::Table, "\n");
    let (path, original) = on_disk("standing", &source);
    assert_eq!(original.standing().expect("asked"), Standing::AsOpened);
    for (bytes, standing) in [
        (&source[..source.len() - 1], Standing::Shorter),
        (&[&source[..], b"\n"].concat()[..], Standing::Longer),
        (&source[..], Standing::Rewritten),
    ] {
        std::fs::write(&path, bytes).expect("written in place");
        assert_eq!(original.standing().expect("asked"), standing);
    }
    assert_eq!(
        FileBytes::from(source).standing().expect("asked"),
        Standing::AsOpened,
        "bytes in memory are nobody else's to change"
    );
    let handed = std::fs::File::open(&path).expect("opens");
    assert_eq!(
        FileBytes::from_handle(handed, 9)
            .and_then(|file| file.standing())
            .expect("asked"),
        Standing::Unknown,
        "a handle somebody else opened says nothing of what they saw"
    );
    std::fs::remove_file(path).expect("this test's own file");
}

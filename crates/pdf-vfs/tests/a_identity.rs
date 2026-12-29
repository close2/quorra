//! What a name in the tree addresses, and that it addresses the same thing from the listing that
//! showed it to the operation that uses it — review 2395's F01 to F05, each written failing
//! first.
//!
//! - **F01**: two embedded files may share one document name, and the listed names are unique;
//!   a read and a removal reach the file the listed name was made from, never the name's first
//!   match.
//! - **F02**: two mounts committing at once over one file — one commits and the other is
//!   `ESTALE`, and neither edit is lost while both report success.
//! - **F03**: the names under `pages/` stay bound to the pages a listing showed until the next
//!   listing (the owner's answer A1404).
//! - **F04**: a document of ten thousand pages or more spells its first page `00001.pdf`, and
//!   that name resolves.
//! - **F05**: a name the document chose may be printable UTF-8, and a bidirectional control is
//!   not listed.
//! - **F10**: a write in flight at a page's name does not shadow the page for a reader.
//!
//! The documents are built here, object by object, because each property needs a document no
//! corpus holds on purpose: two files under one name, six pages that say which they are.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;
use std::sync::{Arc, Barrier};

use pdf_vfs::worker::{Answer, InProcessWorkers, Query, Worker, WorkerError, Workers};
use pdf_vfs::{Config, Errno, FileBacking, MemoryBacking, Vfs, VfsError};

/// A document of these objects, numbered from 1 in order, the first being the catalog, with
/// ISO 32000-2 §7.5.4's cross-reference table and §7.5.5's trailer.
fn built(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(table, "{offset:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.extend_from_slice(table.as_bytes());
    out
}

/// A stream object's text, its `/Length` counted.
fn stream(dictionary: &str, data: &str) -> String {
    format!(
        "<< {dictionary} /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

/// §7.9.2.2's UTF-16BE text string, as a hexadecimal string with its byte order mark.
fn text_string(text: &str) -> String {
    let mut out = String::from("<FEFF");
    for unit in text.encode_utf16() {
        let _ = write!(out, "{unit:04X}");
    }
    out.push('>');
    out
}

/// A tree over these bytes, with the worker in this process.
fn mounted(bytes: Vec<u8>) -> Vfs {
    Vfs::new(
        Box::new(MemoryBacking::new("built.pdf", bytes)),
        Box::new(InProcessWorkers),
        Config::default(),
    )
}

fn names(vfs: &Vfs, path: &str) -> Vec<String> {
    let mut out: Vec<String> = vfs
        .list(path)
        .unwrap_or_else(|error| panic!("{path}: {error}"))
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    out.sort();
    out
}

fn read(vfs: &Vfs, path: &str) -> Vec<u8> {
    vfs.open(path)
        .unwrap_or_else(|error| panic!("{path}: {error}"))
        .bytes()
        .to_vec()
}

fn no_such_path<T: std::fmt::Debug>(outcome: &Result<T, VfsError>) -> bool {
    matches!(outcome, Err(VfsError::NoSuchPath(_)))
}

/// Six pages, each drawing its own number as a word in Helvetica, which §9.6.2.2 makes one of
/// the standard 14 fonts and so needs nothing embedded.
fn six_pages() -> Vec<u8> {
    const WORDS: [&str; 6] = ["one", "two", "three", "four", "five", "six"];
    let kids: Vec<String> = (0_usize..6)
        .map(|index| format!("{} 0 R", index.saturating_add(3)))
        .collect();
    let mut objects = vec![
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        format!("<< /Type /Pages /Kids [{}] /Count 6 >>", kids.join(" ")),
    ];
    for index in 0_usize..6 {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
             /Resources << /Font << /F1 15 0 R >> >> /Contents {} 0 R >>",
            index.saturating_add(9)
        ));
    }
    for word in WORDS {
        objects.push(stream("", &format!("BT /F1 12 Tf 10 50 Td ({word}) Tj ET")));
    }
    objects.push(String::from(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ));
    built(&objects)
}

/// The words the document's pages say now, in order — read after a listing, so that the
/// `text/` names are this generation's positions.
fn words(vfs: &Vfs) -> Vec<String> {
    let pages = names(vfs, "/pages").len();
    (1..=pages)
        .map(|page| {
            String::from_utf8(read(vfs, &format!("/text/{page:04}.txt")))
                .expect("text is UTF-8")
                .trim()
                .to_owned()
        })
        .collect()
}

/// F03 and the owner's answer A1404: a file manager deletes a selection one name at a time from
/// one listing, and the pages deleted are the pages that were selected.
#[test]
fn two_names_deleted_from_one_listing_delete_the_two_pages_it_showed() {
    let vfs = mounted(six_pages());
    assert_eq!(words(&vfs), ["one", "two", "three", "four", "five", "six"]);

    vfs.remove("/pages/0002.pdf")
        .expect("the second page deleted");
    // Until the next listing, `0003.pdf` is still the page the listing showed under it.
    let third = read(&vfs, "/pages/0003.pdf");
    vfs.remove("/pages/0005.pdf")
        .expect("the fifth page deleted");

    // A deleted name is a tombstone until the next listing, not the page that moved into it.
    assert!(no_such_path(&vfs.remove("/pages/0002.pdf")));
    assert!(no_such_path(&vfs.open("/pages/0002.pdf")));
    assert!(no_such_path(&vfs.stat("/pages/0005.pdf")));

    assert_eq!(words(&vfs), ["one", "three", "four", "six"]);
    // And the listing renumbered: `0002.pdf` is now what `0003.pdf` was.
    assert!(read(&vfs, "/pages/0002.pdf") == third);
    assert!(no_such_path(&vfs.stat("/pages/0005.pdf")));
}

/// A1404 and RFC 0003 section 5.2: a name this mount deleted is a tombstone that answers
/// `ENOENT` to every verb until the next listing — a create among them, past the last page as
/// well as before it (ADR 4240). Read as a position instead, `0006.pdf` after the sixth page went
/// is one past the end and appends a page its own name then cannot read.
#[test]
fn a_deleted_name_is_a_tombstone_to_a_create_as_well() {
    let vfs = mounted(six_pages());
    assert_eq!(names(&vfs, "/pages").len(), 6);
    let sixth = read(&vfs, "/pages/0006.pdf");
    // One deletion at a time, so that the last page's name is exactly one past the pages left.
    for name in ["/pages/0006.pdf", "/pages/0002.pdf"] {
        vfs.remove(name).expect("a listed page deleted");
        assert!(no_such_path(&vfs.create(name)), "{name}: create");
        assert!(
            no_such_path(&vfs.create_replacing(name)),
            "{name}: create_replacing"
        );
        assert!(no_such_path(&vfs.write(name, &sixth)), "{name}: write");
        assert!(
            no_such_path(&vfs.consult(name, pdf_vfs::Verb::Write)),
            "{name}: consult"
        );
    }
    assert_eq!(words(&vfs), ["one", "three", "four", "five"]);
}

/// The other half of what a name past the end means while a listing's names are bound: the name
/// after the last one the listing showed is the append, and it answers to the page it appended
/// until the next listing; a name further out is no name at all (ADR 4240).
#[test]
fn the_name_after_the_listings_last_appends_and_answers_to_its_page() {
    let vfs = mounted(six_pages());
    assert_eq!(names(&vfs, "/pages").len(), 6);
    let second = read(&vfs, "/pages/0002.pdf");
    let sixth = read(&vfs, "/pages/0006.pdf");
    vfs.remove("/pages/0002.pdf")
        .expect("the second page deleted");

    assert!(no_such_path(&vfs.create("/pages/0008.pdf")));
    vfs.consult("/pages/0007.pdf", pdf_vfs::Verb::Write)
        .expect("the next name can be asked about");
    let committed = vfs
        .write("/pages/0007.pdf", &second)
        .expect("appended under the name after the listing's last");
    assert_eq!(committed.meaning, pdf_vfs::layout::Write::InsertPages);
    assert_eq!(committed.pages, 6);
    assert!(
        read(&vfs, "/pages/0006.pdf") == sixth,
        "the listed name still reads the page it showed"
    );
    let appended = read(&vfs, "/pages/0007.pdf");

    assert_eq!(words(&vfs), ["one", "three", "four", "five", "six", "two"]);
    // The listing renumbered, and the appended page is the sixth position's.
    assert!(read(&vfs, "/pages/0006.pdf") == appended);
}

/// `Vfs::names` reads a directory for a name's spelling, so while a listing's names are bound it
/// names exactly the names that answer: not a tombstone, and a bound name past the pages the
/// document now holds, an append's among them (A1404, ADR 4240). Read as positions, `0006.pdf`
/// after a deletion would be missing from it, and a face looking that name up without regard to
/// case would not find a page the name still reads (ADR 6749's cost).
#[test]
fn the_names_a_lookup_reads_are_the_bound_names() {
    let vfs = mounted(six_pages());
    assert_eq!(names(&vfs, "/pages").len(), 6);
    let second = read(&vfs, "/pages/0002.pdf");
    let sixth = read(&vfs, "/pages/0006.pdf");
    let looked_up = |vfs: &Vfs| -> Vec<String> {
        let mut out: Vec<String> = vfs
            .names("/pages")
            .expect("the names")
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        out.sort();
        out
    };
    vfs.remove("/pages/0002.pdf")
        .expect("the second page deleted");
    assert_eq!(
        looked_up(&vfs),
        ["0001.pdf", "0003.pdf", "0004.pdf", "0005.pdf", "0006.pdf"]
    );
    vfs.write("/pages/0007.pdf", &second)
        .expect("appended under the name after the listing's last");
    assert_eq!(
        looked_up(&vfs),
        [
            "0001.pdf", "0003.pdf", "0004.pdf", "0005.pdf", "0006.pdf", "0007.pdf"
        ]
    );
    for name in looked_up(&vfs) {
        vfs.stat(&format!("/pages/{name}"))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
    }
    assert!(
        read(&vfs, "/pages/0006.pdf") == sixth,
        "a lookup renumbers nothing"
    );
}

/// F03's other half: an insertion is positional (RFC 0003 section 5.2), and the listed names
/// follow the pages it moved.
#[test]
fn an_insertion_is_positional_and_the_listed_names_follow_their_pages() {
    let vfs = mounted(six_pages());
    assert_eq!(names(&vfs, "/pages").len(), 6);
    let fourth = read(&vfs, "/pages/0004.pdf");
    let one_page = read(&vfs, "/pages/0006.pdf");

    vfs.write("/pages/0003.pdf", &one_page)
        .expect("inserted before the third page");
    assert!(
        read(&vfs, "/pages/0004.pdf") == fourth,
        "the name still reads the page the listing showed"
    );
    assert_eq!(
        words(&vfs),
        ["one", "two", "six", "three", "four", "five", "six"]
    );
}

/// F10: an insertion staged at `0003.pdf` is not what a reader of `0003.pdf` is handed; a new
/// file's name, which the document does not have, is the write in flight.
#[test]
fn a_write_in_flight_does_not_shadow_the_page_at_its_name() {
    let vfs = mounted(six_pages());
    let third = read(&vfs, "/pages/0003.pdf");
    let staged = vfs.create("/pages/0003.pdf").expect("an insertion begun");
    vfs.write_at(staged, 0, b"%PDF-half").expect("written");
    assert!(
        read(&vfs, "/pages/0003.pdf") == third,
        "the page, not the half copy"
    );
    assert_eq!(
        vfs.stat("/pages/0003.pdf").expect("stat").size,
        u64::try_from(third.len()).ok()
    );

    let new = vfs
        .create("/attachments/new.txt")
        .expect("an embedding begun");
    vfs.write_at(new, 0, b"abc").expect("written");
    assert_eq!(read(&vfs, "/attachments/new.txt"), b"abc");
    assert_eq!(
        vfs.stat("/attachments/new.txt").expect("stat").size,
        Some(3)
    );
    vfs.release(staged);
    vfs.release(new);
}

/// Two `FileAttachment` annotations each carrying a file called `photo.jpg`, the name tree
/// filing a third under that key, and a tree entry keyed `a.txt` whose own `/UF` is
/// `report.pdf` beside a different file keyed `report.pdf`.
fn files_sharing_names() -> Vec<u8> {
    let specification = |name: &str, stream: usize| {
        format!("<< /Type /Filespec /F ({name}) /UF ({name}) /EF << /F {stream} 0 R >> >>")
    };
    let annotation = |specification: usize| {
        format!(
            "<< /Type /Annot /Subtype /FileAttachment /Rect [10 10 30 30] /FS {specification} 0 R >>"
        )
    };
    let page = |annotation: usize| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
             /Annots [{annotation} 0 R] >>"
        )
    };
    built(&[
        String::from(
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names \
             [(a.txt) 13 0 R (photo.jpg) 7 0 R (report.pdf) 14 0 R] >> >> >>",
        ),
        String::from("<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>"),
        page(5),
        page(6),
        annotation(8),
        annotation(9),
        specification("photo.jpg", 10),
        specification("photo.jpg", 11),
        specification("photo.jpg", 12),
        stream("/Type /EmbeddedFile", "C"),
        stream("/Type /EmbeddedFile", "A"),
        stream("/Type /EmbeddedFile", "B"),
        specification("report.pdf", 15),
        specification("report.pdf", 16),
        stream("/Type /EmbeddedFile", "X"),
        stream("/Type /EmbeddedFile", "Y"),
    ])
}

/// F01: each listed name reads the file it was made from, and a removal takes out that file or
/// is refused — never another file that shares its name.
#[test]
fn two_files_under_one_name_are_two_names_and_each_reads_its_own_bytes() {
    let vfs = mounted(files_sharing_names());
    // `~2` for the second file of a shared name is this program's spelling (ADR 4051), a choice
    // no clause makes (review 2488's X07).
    assert_eq!(
        names(&vfs, "/attachments"),
        [
            "a.txt",
            "photo.jpg",
            "photo.jpg~2",
            "photo.jpg~3",
            "report.pdf"
        ]
    );
    assert_eq!(read(&vfs, "/attachments/photo.jpg"), b"C");
    assert_eq!(read(&vfs, "/attachments/photo.jpg~2"), b"A");
    assert_eq!(read(&vfs, "/attachments/photo.jpg~3"), b"B");
    assert_eq!(read(&vfs, "/attachments/a.txt"), b"X");
    assert_eq!(
        read(&vfs, "/attachments/report.pdf"),
        b"Y",
        "the tree's key, not the earlier entry whose /UF spells it"
    );

    // An annotation's file is not the tree's to remove, and the tree's `photo.jpg` is another
    // file: refused, and nothing changed.
    assert!(vfs.remove("/attachments/photo.jpg~2").is_err());
    assert_eq!(names(&vfs, "/attachments").len(), 5);
    assert_eq!(read(&vfs, "/attachments/photo.jpg"), b"C");

    vfs.remove("/attachments/report.pdf")
        .expect("the tree entry keyed report.pdf removed");
    assert_eq!(
        read(&vfs, "/attachments/a.txt"),
        b"X",
        "and not a.txt's file"
    );
    vfs.remove("/attachments/photo.jpg")
        .expect("the tree entry keyed photo.jpg removed");
    assert_eq!(
        names(&vfs, "/attachments"),
        ["a.txt", "photo.jpg", "photo.jpg~2"]
    );
    assert_eq!(read(&vfs, "/attachments/photo.jpg"), b"A");
    assert_eq!(read(&vfs, "/attachments/photo.jpg~2"), b"B");
}

/// One page and a name tree filing these files under these keys.
fn filed(files: &[(&str, &str)]) -> Vec<u8> {
    let mut entries = String::new();
    let mut objects = vec![
        String::new(),
        String::from("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        String::from("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> >>"),
    ];
    for (name, data) in files {
        let specification = objects.len().saturating_add(1);
        let _ = write!(entries, "{} {specification} 0 R ", text_string(name));
        objects.push(format!(
            "<< /Type /Filespec /UF {} /EF << /F {} 0 R >> >>",
            text_string(name),
            specification.saturating_add(1)
        ));
        objects.push(stream("/Type /EmbeddedFile", data));
    }
    objects[0] = format!(
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [{entries}] >> >> >>"
    );
    built(&objects)
}

/// 3401-N02: a name a document files something under may be of any length (§7.11.4.1), and an entry of a
/// directory at most 255 bytes, so a longer name is listed cut, with its extension, and one more file of
/// it with its number; each reads its own bytes.
#[test]
fn a_name_longer_than_a_directory_takes_is_cut_and_reads_its_file() {
    let long = "ä".repeat(200);
    let (one, two) = (format!("{long}.txt"), format!("{long}b.txt"));
    let vfs = mounted(filed(&[
        (&one, "one"),
        (&two, "two"),
        ("short.txt", "three"),
    ]));
    let first = format!("{}.txt", "ä".repeat(125));
    let second = format!("{}.txt~2", "ä".repeat(124));
    let listed = names(&vfs, "/attachments");
    assert!(listed.iter().all(|name| name.len() <= 255), "{listed:?}");
    assert_eq!(listed, ["short.txt", second.as_str(), &first]);
    assert_eq!(read(&vfs, &format!("/attachments/{first}")), b"one");
    assert_eq!(read(&vfs, &format!("/attachments/{second}")), b"two");
}

/// F05 and the owner's answer A1404: a document's own Unicode name is listed, and the listed name
/// resolves; a bidirectional control is not listed at all.
#[test]
fn a_document_chosen_unicode_name_is_listed_and_answers_to_its_name() {
    let vfs = mounted(filed(&[
        ("Größe.txt", "x"),
        ("txt\u{202e}.exe", "z"),
        ("報告.pdf", "y"),
    ]));
    let listed = names(&vfs, "/attachments");
    assert!(listed.contains(&"Größe.txt".to_owned()), "{listed:?}");
    assert_eq!(read(&vfs, "/attachments/Größe.txt"), b"x");
    assert_eq!(read(&vfs, "/attachments/報告.pdf"), b"y");
    assert!(
        listed
            .iter()
            .all(|name| !name.contains(['\u{202e}', '\u{202d}', '\u{2066}'])),
        "{listed:?}"
    );
    // `_` in a bidirectional control's place is this program's spelling (ADR 4051, A1404), not a
    // clause's (review 2488's X07).
    assert_eq!(read(&vfs, "/attachments/txt_.exe"), b"z");

    vfs.write("/attachments/Übersicht.txt", b"new")
        .expect("a Unicode name a person chose is embedded");
    assert_eq!(read(&vfs, "/attachments/Übersicht.txt"), b"new");
    vfs.remove("/attachments/Größe.txt")
        .expect("removed by its own name");
    assert!(!names(&vfs, "/attachments").contains(&"Größe.txt".to_owned()));
}

/// F04: twelve thousand pages, which RFC 0003 section 4's "width from page count" spells with
/// five digits, and the first of which is `00001.pdf` and nothing else.
#[test]
fn a_document_of_twelve_thousand_pages_names_its_first_page_with_five_digits() {
    const PAGES: usize = 12_000;
    let kids: Vec<String> = (0..PAGES)
        .map(|index| format!("{} 0 R", index.saturating_add(4)))
        .collect();
    let mut objects = vec![
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {PAGES} >>",
            kids.join(" ")
        ),
        stream("", ""),
    ];
    objects.extend((0..PAGES).map(|_| {
        String::from(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
             /Contents 3 0 R >>",
        )
    }));
    let vfs = mounted(built(&objects));
    let listed = names(&vfs, "/pages");
    assert_eq!(listed.len(), PAGES);
    assert_eq!(listed.first().map(String::as_str), Some("00001.pdf"));
    vfs.stat("/pages/00001.pdf")
        .expect("the name the listing gave resolves");
    vfs.stat("/text/09999.txt")
        .expect("and so does every name below ten thousand");
    assert!(no_such_path(&vfs.stat("/pages/0001.pdf")));
}

/// Workers whose answer to an update waits until every mount has computed its own, so that the
/// two commits race exactly where review 2395's F02 says they do: after the worker's answer,
/// before the replacement.
#[derive(Debug)]
struct Meeting(Arc<Barrier>);

impl Workers for Meeting {
    fn spawn(
        &self,
        bytes: pdf_syntax::FileBytes,
        password: Option<&pdf_transform::Secret>,
        policy: pdf_transform::Policy,
        budget: pdf_transform::Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        Ok(Box::new(Met {
            inner: InProcessWorkers.spawn(bytes, password, policy, budget)?,
            barrier: Arc::clone(&self.0),
        }))
    }
}

#[derive(Debug)]
struct Met {
    inner: Box<dyn Worker>,
    barrier: Arc<Barrier>,
}

impl Worker for Met {
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError> {
        let answer = self.inner.ask(query);
        if matches!(query, Query::Attach { .. }) {
            self.barrier.wait();
        }
        answer
    }

    fn ask_consented(&self, query: &Query) -> Result<Answer, WorkerError> {
        self.inner.ask_consented(query)
    }

    fn is_alive(&self) -> bool {
        self.inner.is_alive()
    }
}

/// F02: two mounts of one file commit at the same moment. Either both edits are in the file or
/// exactly one commit answered `ESTALE` and the other's edit is there — never two successes and
/// one edit.
#[test]
fn two_mounts_committing_at_once_lose_no_edit() {
    let directory = std::env::temp_dir().join(format!("pdf-vfs-f02-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let document = directory.join("shared.pdf");
    std::fs::write(&document, filed(&[("first.txt", "1")])).expect("written");

    let barrier = Arc::new(Barrier::new(2));
    let mount = || {
        Vfs::new(
            Box::new(FileBacking::new(&document)),
            Box::new(Meeting(Arc::clone(&barrier))),
            Config::default(),
        )
    };
    let (one, two) = (mount(), mount());
    let outcomes = std::thread::scope(|scope| {
        let a = scope.spawn(|| one.write("/attachments/from-one.txt", b"one"));
        let b = scope.spawn(|| two.write("/attachments/from-two.txt", b"two"));
        [a.join().expect("joined"), b.join().expect("joined")]
    });

    let after = Vfs::new(
        Box::new(FileBacking::new(&document)),
        Box::new(InProcessWorkers),
        Config::default(),
    );
    let listed = names(&after, "/attachments");
    let landed = |name: &str| listed.contains(&name.to_owned());
    let stale = outcomes
        .iter()
        .filter(|outcome| matches!(outcome, Err(error) if error.errno() == Errno::Stale))
        .count();
    let _ = std::fs::remove_dir_all(&directory);
    match (landed("from-one.txt"), landed("from-two.txt")) {
        (true, true) => assert!(outcomes.iter().all(Result::is_ok), "{outcomes:?}"),
        (true, false) | (false, true) => assert_eq!(stale, 1, "{outcomes:?} with {listed:?}"),
        (false, false) => panic!("neither edit landed: {outcomes:?}"),
    }
    assert!(landed("first.txt"));
}

/// F02's second half: the document truncated back to an earlier revision between the worker's
/// answer and the commit. The revision is a prefix of the update, so the §7.5.6 check alone
/// passes; the key read again is what refuses it.
#[test]
fn a_document_reverted_under_a_commit_is_not_restored_by_it() {
    let original = filed(&[("first.txt", "1")]);
    let backing = Arc::new(MemoryBacking::new("reverted.pdf", original.clone()));
    let vfs = Vfs::new(
        Box::new(Shared(Arc::clone(&backing))),
        Box::new(Reverting {
            backing: Arc::clone(&backing),
            to: original.clone(),
        }),
        Config::default(),
    );
    vfs.write("/attachments/second.txt", b"2")
        .expect("the first commit lands");
    let revised = {
        use pdf_vfs::generation::Backing as _;
        let bytes = backing.bytes().expect("readable");
        bytes.read(0..bytes.len()).into_owned()
    };
    assert!(revised.len() > original.len());
    match vfs.write("/attachments/third.txt", b"3") {
        Err(error) => assert_eq!(error.errno(), Errno::Stale, "{error}"),
        Ok(committed) => panic!("committed over a revert: {committed:?}"),
    }
}

#[derive(Debug)]
struct Shared(Arc<MemoryBacking>);

impl pdf_vfs::generation::Backing for Shared {
    fn generation(&self) -> std::io::Result<pdf_vfs::generation::Generation> {
        self.0.generation()
    }
    fn bytes(&self) -> std::io::Result<pdf_syntax::FileBytes> {
        self.0.bytes()
    }
    fn describe(&self) -> String {
        self.0.describe()
    }
    fn commit(&self, bytes: &[u8]) -> std::io::Result<()> {
        self.0.commit(bytes)
    }
    fn commit_over(
        &self,
        from: &pdf_vfs::generation::Generation,
        bytes: &[u8],
        check: &dyn Fn(&pdf_syntax::FileBytes) -> Result<(), String>,
    ) -> Result<(), pdf_vfs::generation::CommitError> {
        self.0.commit_over(from, bytes, check)
    }
}

/// Workers whose second update puts the document back to `to` after answering — a foreign
/// program's revert landing between the answer and the commit.
#[derive(Debug)]
struct Reverting {
    backing: Arc<MemoryBacking>,
    to: Vec<u8>,
}

impl Workers for Reverting {
    fn spawn(
        &self,
        bytes: pdf_syntax::FileBytes,
        password: Option<&pdf_transform::Secret>,
        policy: pdf_transform::Policy,
        budget: pdf_transform::Budget,
    ) -> Result<Box<dyn Worker>, WorkerError> {
        Ok(Box::new(Reverts {
            inner: InProcessWorkers.spawn(bytes, password, policy, budget)?,
            backing: Arc::clone(&self.backing),
            to: self.to.clone(),
        }))
    }
}

#[derive(Debug)]
struct Reverts {
    inner: Box<dyn Worker>,
    backing: Arc<MemoryBacking>,
    to: Vec<u8>,
}

impl Worker for Reverts {
    fn ask(&self, query: &Query) -> Result<Answer, WorkerError> {
        let answer = self.inner.ask(query);
        if let Query::Attach { name, .. } = query
            && name == "third.txt"
        {
            self.backing.replace(self.to.clone());
        }
        answer
    }

    fn ask_consented(&self, query: &Query) -> Result<Answer, WorkerError> {
        self.inner.ask_consented(query)
    }

    fn is_alive(&self) -> bool {
        self.inner.is_alive()
    }
}

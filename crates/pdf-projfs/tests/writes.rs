//! The face's writes, asked as a projection asks them, on every platform (ADRs 6749, 6781).
//!
//! RFC 0003 section 5.2: a delete of `pages/NNNN.pdf` deletes the page the last listing showed
//! under the name, a copy into `pages/` under a new name inserts the copied document's pages, and
//! a copy onto a name that holds a page replaces it (A1532). Windows reports a delete before it
//! acts ([`Operation::Delete`]), a copy as a new file ([`Operation::Create`]), a copy onto a
//! projected file as a first write into it ([`Operation::Modify`]), and either copy's close after
//! its bytes are written ([`Provider::written`]); these tests ask the face exactly those
//! questions, in that order, and read what the document says afterwards through the core.
//!
//! Every expected value is the section's or the owner's answer A1404's: the pages that remain
//! are named by the words they draw, so no value here is the face's own say-so.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

mod support;

use pdf_projfs::{Placeholders, Projected};
use pdf_vfs::worker::InProcessWorkers;
use pdf_vfs::{Config, MemoryBacking, Vfs};
use windows_projection::{Listing, Operation, ProjectionError, Provider, Refusal, Unwritten};

/// Everything the face logged.
type Journal = Arc<Mutex<Vec<String>>>;

fn projected() -> (Projected, Journal) {
    let journal: Journal = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&journal);
    let face = Projected::new(
        Vfs::new(
            Box::new(MemoryBacking::new("six.pdf", support::six_pages())),
            Box::new(InProcessWorkers),
            Config::default(),
        ),
        Box::new(move |sentence: &str| {
            sink.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(sentence.to_owned());
        }),
    );
    (face, journal)
}

/// The bytes the face answers for `path`, read whole, as Windows reads a placeholder: its size
/// first, then its bytes.
fn read(face: &Projected, path: &str) -> Vec<u8> {
    let size = face
        .entry(path)
        .unwrap_or_else(|refusal| panic!("{path}: {refusal:?}"))
        .size;
    face.read(path, 0, u32::try_from(size).expect("small"))
        .unwrap_or_else(|refusal| panic!("{path}: {refusal:?}"))
}

/// The words the document's pages draw now, in order, from a fresh listing of the projection.
fn words(face: &Projected) -> Vec<String> {
    let pages = face.list("pages", Listing::Whole).expect("the pages").len();
    (1..=pages)
        .map(|page| {
            String::from_utf8(read(face, &format!("text\\{page:04}.txt")))
                .expect("text is UTF-8")
                .trim()
                .to_owned()
        })
        .collect()
}

/// A file under the temporary directory holding `bytes`, as a copied file is on disk when
/// Windows reports its close; removed when dropped.
struct Copied(PathBuf);

impl Copied {
    fn new(name: &str, bytes: &[u8]) -> Self {
        let path =
            std::env::temp_dir().join(format!("quorrafs-written-{name}-{}", std::process::id()));
        std::fs::write(&path, bytes).expect("a temporary file");
        Self(path)
    }
}

impl Drop for Copied {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// What a deletion warns of and nothing else: §7.5.6 leaves the deleted page's bytes in the
/// file, which the core says beside every page it deletes or replaces.
fn only_deletions_warned(journal: &Journal) {
    let journal = journal.lock().expect("journal");
    assert!(
        journal
            .iter()
            .all(|line| line.contains("§7.5.6 leaves a deleted object's bytes in the file")),
        "{journal:?}"
    );
}

/// A copy as Windows reports it: the new name, then the close after its bytes were written.
fn copy(face: &Projected, path: &str, file: &Copied) -> Result<(), Unwritten> {
    face.allow(path, Operation::Create)
        .map_err(Unwritten::Kept)?;
    face.written(path, &file.0)
}

/// A copy onto a projected file as Windows reports it: the first write into it, asked before it
/// is made, then the close after its bytes were written.
fn overwrite(face: &Projected, path: &str, file: &Copied) -> Result<(), Unwritten> {
    face.allow(path, Operation::Modify)
        .map_err(Unwritten::Discarded)?;
    face.written(path, &file.0)
}

/// A1404: a file manager deletes a selection one name at a time from one listing, and the pages
/// deleted are the two the listing showed under those names — the second and the fifth, not the
/// second and the sixth.
#[test]
fn two_names_deleted_from_one_listing_delete_the_two_pages_it_showed() {
    let (face, journal) = projected();
    assert_eq!(words(&face), ["one", "two", "three", "four", "five", "six"]);

    assert_eq!(face.allow("pages\\0002.pdf", Operation::Delete), Ok(()));
    assert_eq!(face.allow("PAGES\\0005.PDF", Operation::Delete), Ok(()));

    assert_eq!(words(&face), ["one", "three", "four", "six"]);
    only_deletions_warned(&journal);
}

/// RFC 0003 section 5.2: "a name this mount deleted is a tombstone that answers `ENOENT` to every
/// verb", asked through each question a projection can put to the face.
#[test]
fn a_deleted_name_answers_not_found_to_every_verb() {
    let (face, journal) = projected();
    let listed = face.list("pages", Listing::Whole).expect("the pages");
    assert_eq!(listed.len(), 6);
    let sixth = read(&face, "pages\\0006.pdf");
    assert_eq!(face.allow("pages\\0002.pdf", Operation::Delete), Ok(()));

    assert_eq!(face.entry("pages\\0002.pdf"), Err(Refusal::NotFound));
    assert_eq!(face.read("pages\\0002.pdf", 0, 1), Err(Refusal::NotFound));
    assert_eq!(
        face.allow("pages\\0002.pdf", Operation::Delete),
        Err(Refusal::NotFound),
        "a second deletion of the name cannot shift onto the next page"
    );
    let copied = Copied::new("tombstone", &sixth);
    assert_eq!(
        copy(&face, "pages\\0002.pdf", &copied),
        Err(Unwritten::Kept(Refusal::NotFound)),
        "a copy onto the name is no insertion either"
    );
    let journal = journal.lock().expect("journal");
    assert!(
        journal
            .iter()
            .all(|line| line.starts_with("/pages/0002.pdf: ")),
        "{journal:?}"
    );
    assert!(
        journal.iter().any(|line| line.contains("delete refused")),
        "{journal:?}"
    );
    assert!(
        journal.iter().any(|line| line.contains("create refused")),
        "{journal:?}"
    );
    assert!(
        journal
            .iter()
            .any(|line| line.contains("not written into the document")),
        "{journal:?}"
    );
}

/// RFC 0003 section 5.2: through either face a new name is one past the last page and appends,
/// "after which the incumbent keeps its name too" — here after a deletion, so that the names
/// after the tombstone are seen to keep their pages as well.
#[test]
fn an_insertion_keeps_the_incumbents_names() {
    let (face, journal) = projected();
    assert_eq!(
        face.list("pages", Listing::Whole).expect("the pages").len(),
        6
    );
    let second = read(&face, "pages\\0002.pdf");
    let fifth = read(&face, "pages\\0005.pdf");
    let sixth = read(&face, "pages\\0006.pdf");
    assert_eq!(face.allow("pages\\0002.pdf", Operation::Delete), Ok(()));

    let copied = Copied::new("insertion", &second);
    assert_eq!(copy(&face, "pages\\0007.pdf", &copied), Ok(()));

    assert!(
        read(&face, "pages\\0005.pdf") == fifth,
        "the fifth name reads the page it showed"
    );
    assert!(read(&face, "pages\\0006.pdf") == sixth, "and the sixth");
    let appended = read(&face, "pages\\0007.pdf");
    assert_eq!(words(&face), ["one", "three", "four", "five", "six", "two"]);
    assert!(
        read(&face, "pages\\0006.pdf") == appended,
        "the next listing renumbers"
    );
    only_deletions_warned(&journal);
}

/// A copy the core refuses stays the person's, with the core's sentence in the log: Windows
/// reported it after it was made, so the log is the only place the refusal can be read.
#[test]
fn a_copy_the_core_refuses_is_refused_by_name_and_stays_the_persons() {
    let (face, journal) = projected();
    assert_eq!(
        face.list("pages", Listing::Whole).expect("the pages").len(),
        6
    );
    let not_a_document = Copied::new("not-a-document", b"plain text, not a PDF\n");
    assert!(matches!(
        copy(&face, "pages\\0007.pdf", &not_a_document),
        Err(Unwritten::Kept(_))
    ));
    assert_eq!(
        face.list("pages", Listing::Whole).expect("the pages").len(),
        6
    );
    assert!(
        journal
            .lock()
            .expect("journal")
            .iter()
            .any(|line| line.starts_with("/pages/0007.pdf: the copy was not written")),
        "{:?}",
        journal.lock().expect("journal")
    );
    // Still the person's file, which they may delete without asking the document.
    assert_eq!(face.allow("pages\\0007.pdf", Operation::Delete), Ok(()));

    // A derived directory refuses at the new name, before any byte is written.
    journal.lock().expect("journal").clear();
    assert_eq!(face.allow("text\\0001.txt", Operation::Create), Ok(()));
    assert!(
        journal
            .lock()
            .expect("journal")
            .iter()
            .any(|line| line.starts_with("/text/0001.txt: create refused")),
        "{:?}",
        journal.lock().expect("journal")
    );
}

/// RFC 0003 section 5.2's other pair, through the same two callbacks: a file copied into
/// `attachments/` is embedded (§7.11.4's name tree gains an entry), and deleting it removes it.
#[test]
fn a_file_copied_into_attachments_is_embedded_and_its_delete_removes_it() {
    let (face, _) = projected();
    let note = b"a note beside the pages\n";
    let copied = Copied::new("attachment", note);
    assert_eq!(copy(&face, "attachments\\note.txt", &copied), Ok(()));
    let listed: Vec<String> = face
        .list("attachments", Listing::Whole)
        .expect("the attachments")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(listed, ["note.txt"]);
    assert_eq!(read(&face, "ATTACHMENTS\\NOTE.TXT"), note);

    assert_eq!(
        face.allow("attachments\\note.txt", Operation::Delete),
        Ok(())
    );
    assert!(
        face.list("attachments", Listing::Whole)
            .map_or(true, |entries| entries.is_empty())
    );
}

/// A program may look a name up between two deletions — `ren` does, before it renames — and
/// Windows asks that lookup as an enumeration of the directory under the name: it is not a
/// listing anybody saw, so it renumbers nothing, and the second deletion still takes the page the
/// listing showed (A1404).
#[test]
fn a_lookup_of_one_name_between_two_deletions_renumbers_nothing() {
    let (face, journal) = projected();
    assert_eq!(
        face.list("pages", Listing::Whole).expect("the pages").len(),
        6
    );
    assert_eq!(face.allow("pages\\0002.pdf", Operation::Delete), Ok(()));
    face.list("pages", Listing::OneName).expect("a lookup");
    assert_eq!(face.allow("pages\\0005.pdf", Operation::Delete), Ok(()));
    assert_eq!(words(&face), ["one", "three", "four", "six"]);
    only_deletions_warned(&journal);
}

/// Windows resolves a name without regard to case, and a person may type one in any: after a
/// deletion the listing's names stay bound (A1404), so `0006.pdf` still reads the page it showed
/// though the document now holds five, and so does `0006.PDF`. A lookup of one name lists it too,
/// and lists no tombstone.
#[test]
fn a_name_in_another_case_past_the_pages_held_reads_its_page() {
    let (face, journal) = projected();
    assert_eq!(
        face.list("pages", Listing::Whole).expect("the pages").len(),
        6
    );
    let sixth = read(&face, "pages\\0006.pdf");
    assert_eq!(face.allow("pages\\0002.pdf", Operation::Delete), Ok(()));

    assert!(read(&face, "PAGES\\0006.PDF") == sixth);
    let looked_up: Vec<String> = face
        .list("Pages", Listing::OneName)
        .expect("a lookup")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert!(
        looked_up.iter().any(|name| name == "0006.pdf"),
        "{looked_up:?}"
    );
    assert!(
        !looked_up.iter().any(|name| name == "0002.pdf"),
        "{looked_up:?}"
    );
    assert_eq!(face.entry("pages\\0002.PDF"), Err(Refusal::NotFound));
    assert_eq!(face.allow("pages\\0006.PDF", Operation::Delete), Ok(()));
    assert_eq!(words(&face), ["one", "three", "four", "five"]);
    only_deletions_warned(&journal);
}

/// A1532: a copy onto `pages/NNNN.pdf` replaces the page the last listing showed under the name
/// with the copied document's pages, bound as a deletion is, so the names after it keep their
/// pages — here after a deletion from the same listing, so the replaced page is the one the name
/// showed and not the one at that position now.
#[test]
fn a_replacement_keeps_the_names_after_it_on_their_pages() {
    let (face, journal) = projected();
    assert_eq!(
        face.list("pages", Listing::Whole).expect("the pages").len(),
        6
    );
    let fourth = read(&face, "pages\\0004.pdf");
    let fifth = read(&face, "pages\\0005.pdf");
    let sixth = read(&face, "pages\\0006.pdf");
    assert_eq!(face.allow("pages\\0001.pdf", Operation::Delete), Ok(()));

    let copied = Copied::new("replacement", &sixth);
    assert_eq!(overwrite(&face, "PAGES\\0003.PDF", &copied), Ok(()));

    assert!(
        read(&face, "pages\\0004.pdf") == fourth,
        "the fourth name reads the page it showed"
    );
    assert!(read(&face, "pages\\0005.pdf") == fifth, "and the fifth");
    assert!(read(&face, "pages\\0006.pdf") == sixth, "and the sixth");
    assert_eq!(words(&face), ["two", "six", "four", "five", "six"]);
    only_deletions_warned(&journal);
}

/// A replacement the core refuses only at the close — bytes that are not a document — is
/// discarded from the folder at once, so the name reads the page the document still holds there
/// rather than the file it did not take; the core's sentence is in the log (ADR 6829).
#[test]
fn a_replacement_the_core_refuses_at_the_close_is_discarded() {
    let (face, journal) = projected();
    assert_eq!(
        face.list("pages", Listing::Whole).expect("the pages").len(),
        6
    );
    let second = read(&face, "pages\\0002.pdf");
    let not_a_document = Copied::new("not-a-page", b"plain text, not a PDF\n");
    assert!(matches!(
        overwrite(&face, "pages\\0002.pdf", &not_a_document),
        Err(Unwritten::Discarded(_))
    ));
    assert_eq!(
        words(&face),
        ["one", "two", "three", "four", "five", "six"],
        "nothing was replaced"
    );
    assert!(
        read(&face, "pages\\0002.pdf") == second,
        "the name reads its page"
    );
    assert!(
        journal.lock().expect("journal").iter().any(|line| line
            .starts_with("/pages/0002.pdf: the copy was not written")
            && line.contains("removed from the projection's folder")),
        "{:?}",
        journal.lock().expect("journal")
    );
    // Not the person's: a delete of the name is the page's, asked of the core.
    assert_eq!(face.allow("pages\\0002.pdf", Operation::Delete), Ok(()));
    assert_eq!(words(&face), ["one", "three", "four", "five", "six"]);
}

/// RFC 0003 section 5.2's tombstone answers "`ENOENT` to every verb", a replacement's among them:
/// the write is refused before Windows makes it, and the core's reason is in the log.
#[test]
fn a_replacement_of_a_deleted_name_answers_not_found() {
    let (face, journal) = projected();
    assert_eq!(
        face.list("pages", Listing::Whole).expect("the pages").len(),
        6
    );
    assert_eq!(face.allow("pages\\0002.pdf", Operation::Delete), Ok(()));
    assert_eq!(
        face.allow("pages\\0002.pdf", Operation::Modify),
        Err(Refusal::NotFound)
    );
    assert_eq!(
        words(&face),
        ["one", "three", "four", "five", "six"],
        "nothing was replaced"
    );
    assert!(
        journal
            .lock()
            .expect("journal")
            .iter()
            .any(|line| line.starts_with("/pages/0002.pdf: write refused")),
        "{:?}",
        journal.lock().expect("journal")
    );
}

/// RFC 0003 section 5.2: overwriting `meta/info.json` sets the §14.3.3 entries it states, and the
/// file is the whole of Table 349, so what is read back is what was written.
#[test]
fn an_overwrite_of_the_information_dictionary_reads_back() {
    let (face, _) = projected();
    let copied = Copied::new(
        "information",
        br#"{"title": "a title the face wrote", "trapped": "False"}"#,
    );
    assert_eq!(overwrite(&face, "META\\INFO.JSON", &copied), Ok(()));
    let stated = String::from_utf8(read(&face, "meta\\info.json")).expect("UTF-8");
    assert!(
        stated.contains("\"title\": \"a title the face wrote\""),
        "{stated}"
    );
    assert!(stated.contains("\"trapped\": \"False\""), "{stated}");
}

/// An embedded file's name has no replacing verb (RFC 0003 section 5.2 gives `attachments/` an
/// embedding and a removal), so a write into one is refused by name before Windows makes it.
#[test]
fn a_write_into_an_embedded_file_is_refused_by_name() {
    let (face, journal) = projected();
    let note = b"a note beside the pages\n";
    let copied = Copied::new("embedded", note);
    assert_eq!(copy(&face, "attachments\\note.txt", &copied), Ok(()));
    assert_eq!(
        face.allow("attachments\\note.txt", Operation::Modify),
        Err(Refusal::Denied)
    );
    assert_eq!(read(&face, "attachments\\note.txt"), note);
    assert!(
        journal
            .lock()
            .expect("journal")
            .iter()
            .any(|line| line.starts_with("/attachments/note.txt: write refused")),
        "{:?}",
        journal.lock().expect("journal")
    );
}

/// A program that writes a file in two opens has both its writes taken: the page the first close
/// replaced holds what the second one wrote, in the same place and once (review 3208's B11).
#[test]
fn a_second_write_of_a_replaced_page_is_the_page() {
    let (face, journal) = projected();
    face.list("pages", Listing::Whole).expect("the pages");
    let fifth = read(&face, "pages\\0005.pdf");
    let sixth = read(&face, "pages\\0006.pdf");
    let first = Copied::new("twice-first", &sixth);
    assert_eq!(overwrite(&face, "pages\\0002.pdf", &first), Ok(()));
    let second = Copied::new("twice-second", &fifth);
    assert_eq!(face.written("PAGES\\0002.PDF", &second.0), Ok(()));
    assert_eq!(
        words(&face),
        ["one", "five", "three", "four", "five", "six"]
    );
    only_deletions_warned(&journal);
}

/// The same for a new name: the page the first close appended, and the file the first close
/// embedded, hold the second write, whatever a listing between the two renumbered.
#[test]
fn a_second_write_of_a_new_name_replaces_what_the_first_filed() {
    let (face, _) = projected();
    face.list("pages", Listing::Whole).expect("the pages");
    let fifth = read(&face, "pages\\0005.pdf");
    assert_eq!(face.allow("pages\\0002.pdf", Operation::Delete), Ok(()));
    let first = Copied::new("new-first", &fifth);
    assert_eq!(copy(&face, "pages\\0007.pdf", &first), Ok(()));
    assert_eq!(
        words(&face),
        ["one", "three", "four", "five", "six", "five"]
    );
    let third = read(&face, "pages\\0002.pdf");
    let second = Copied::new("new-second", &third);
    assert_eq!(face.written("pages\\0007.pdf", &second.0), Ok(()));
    assert_eq!(
        words(&face),
        ["one", "three", "four", "five", "six", "three"]
    );

    let half = Copied::new("half", b"half");
    assert_eq!(copy(&face, "attachments\\note.txt", &half), Ok(()));
    let whole = Copied::new("whole", b"half and half");
    assert_eq!(face.written("attachments\\note.txt", &whole.0), Ok(()));
    assert_eq!(read(&face, "attachments\\note.txt"), b"half and half");
    assert_eq!(
        face.list("attachments", Listing::Whole).expect("one").len(),
        1
    );
}

/// A second write the document cannot take is said, and the file does not stay in the page's
/// place: here one that is no document, over a page the first write did replace.
#[test]
fn a_second_write_the_core_refuses_is_said() {
    let (face, journal) = projected();
    face.list("pages", Listing::Whole).expect("the pages");
    let sixth = read(&face, "pages\\0006.pdf");
    let first = Copied::new("said-first", &sixth);
    assert_eq!(overwrite(&face, "pages\\0002.pdf", &first), Ok(()));
    let second = Copied::new("said-second", b"plain text, not a PDF\n");
    assert!(matches!(
        face.written("pages\\0002.pdf", &second.0),
        Err(Unwritten::Discarded(_))
    ));
    assert_eq!(words(&face), ["one", "six", "three", "four", "five", "six"]);
    assert!(said(&journal, "/pages/0002.pdf: ", "earlier write"));
}

/// A close of a file nobody here ever saw opened is said too: the bytes went nowhere, and the
/// person is owed that sentence rather than an `Ok` (review 3208's B11).
#[test]
fn a_write_of_a_name_nobody_asked_about_is_said() {
    let (face, journal) = projected();
    let bytes = Copied::new("unasked", b"bytes");
    assert!(face.written("pages\\0003.pdf", &bytes.0).is_err());
    assert!(said(
        &journal,
        "/pages/0003.pdf: ",
        "not written into the document"
    ));
}

/// Whether one line of the journal starts with `start` and holds `words`.
fn said(journal: &Journal, start: &str, words: &str) -> bool {
    let journal = journal.lock().expect("journal");
    let found = journal
        .iter()
        .any(|line| line.starts_with(start) && line.contains(words));
    if !found {
        println!("{journal:?}");
    }
    found
}

/// A Windows that will not let go of the names it is given until it is told to, and that notes
/// what it was asked.
#[derive(Default)]
struct Windows {
    held: Mutex<Vec<String>>,
    asked: Mutex<Vec<String>>,
}

impl Windows {
    fn hold(&self, names: &[&str]) {
        *self.held.lock().expect("held") = names.iter().map(|name| (*name).to_owned()).collect();
    }

    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.asked.lock().expect("asked"))
    }

    fn answer(&self, call: &'static str, path: &str) -> Result<(), ProjectionError> {
        self.asked
            .lock()
            .expect("asked")
            .push(format!("{call} {path}"));
        if self
            .held
            .lock()
            .expect("held")
            .iter()
            .any(|held| held == path)
        {
            return Err(ProjectionError::Call {
                call: "PrjDeleteFile",
                code: 0x8007_0020,
                message: String::from("another program is using this file"),
            });
        }
        Ok(())
    }
}

impl Placeholders for Windows {
    fn forget(&self, path: &str) -> Result<(), ProjectionError> {
        self.answer("forget", path)
    }

    fn discard(&self, path: &str) -> Result<(), ProjectionError> {
        self.answer("discard", path)
    }
}

/// A name Windows would not forget is said once, asked for again by every look, and asked for no
/// more once it is gone; a look that finds the document as it was asks nothing (review 3208's
/// B12).
#[test]
fn a_name_windows_keeps_is_asked_for_until_it_goes() {
    let (face, journal) = projected();
    let windows = Windows::default();
    face.list("pages", Listing::Whole).expect("the pages");
    face.catch_up(&windows);
    assert_eq!(windows.asked(), Vec::<String>::new());

    let sixth = read(&face, "pages\\0006.pdf");
    let copied = Copied::new("kept-name", &sixth);
    assert_eq!(overwrite(&face, "pages\\0002.pdf", &copied), Ok(()));
    windows.hold(&["pages\\0003.pdf"]);
    face.catch_up(&windows);
    let asked = windows.asked();
    assert!(
        asked.contains(&String::from("discard pages\\0002.pdf")),
        "{asked:?}"
    );
    assert!(
        asked.contains(&String::from("forget pages\\0003.pdf")),
        "{asked:?}"
    );
    assert!(
        asked.contains(&String::from("forget pages\\0004.pdf")),
        "{asked:?}"
    );
    assert!(said(&journal, "/pages/0003.pdf: ", "would not let it go"));

    let lines = journal.lock().expect("journal").len();
    face.catch_up(&windows);
    assert_eq!(windows.asked(), ["forget pages\\0003.pdf"]);
    assert_eq!(journal.lock().expect("journal").len(), lines, "said once");
    windows.hold(&[]);
    face.catch_up(&windows);
    assert_eq!(windows.asked(), ["forget pages\\0003.pdf"]);
    face.catch_up(&windows);
    assert_eq!(windows.asked(), Vec::<String>::new());
}

/// A written file Windows would not discard is asked for again too, and stays a file whose next
/// close is a second write.
#[test]
fn a_written_file_windows_keeps_is_still_written_through() {
    let (face, journal) = projected();
    let windows = Windows::default();
    face.list("pages", Listing::Whole).expect("the pages");
    let sixth = read(&face, "pages\\0006.pdf");
    let fifth = read(&face, "pages\\0005.pdf");
    let first = Copied::new("kept-first", &sixth);
    assert_eq!(overwrite(&face, "pages\\0002.pdf", &first), Ok(()));
    windows.hold(&["pages\\0002.pdf"]);
    face.catch_up(&windows);
    assert!(said(&journal, "/pages/0002.pdf: ", "would not let it go"));
    let second = Copied::new("kept-second", &fifth);
    assert_eq!(face.written("pages\\0002.pdf", &second.0), Ok(()));
    assert_eq!(
        words(&face),
        ["one", "five", "three", "four", "five", "six"]
    );
    windows.hold(&[]);
    windows.asked();
    face.catch_up(&windows);
    assert!(
        windows
            .asked()
            .contains(&String::from("discard pages\\0002.pdf"))
    );
    face.catch_up(&windows);
    assert_eq!(windows.asked(), Vec::<String>::new());
}

/// A file made again under a name whose earlier file was deleted is the person's until its own
/// close: a look in between does not discard it in the deleted one's place.
#[test]
fn a_file_made_again_is_not_discarded_for_the_one_before_it() {
    let (face, _) = projected();
    let windows = Windows::default();
    let first = Copied::new("again-first", b"first");
    assert_eq!(copy(&face, "attachments\\note.txt", &first), Ok(()));
    assert_eq!(
        face.allow("attachments\\note.txt", Operation::Delete),
        Ok(())
    );
    assert_eq!(
        face.allow("attachments\\note.txt", Operation::Create),
        Ok(())
    );
    face.catch_up(&windows);
    let asked = windows.asked();
    assert!(
        !asked.iter().any(|call| call.starts_with("discard")),
        "{asked:?}"
    );
    let second = Copied::new("again-second", b"second");
    assert_eq!(face.written("attachments\\note.txt", &second.0), Ok(()));
    assert_eq!(read(&face, "attachments\\note.txt"), b"second");
}

/// Two programs that close one file at once are answered one after the other: the document holds
/// one of the two writes whole, and the name once.
#[test]
fn two_closes_of_one_new_name_file_it_once() {
    let (face, _) = projected();
    let (left, right) = (
        Copied::new("both-left", b"the left one"),
        Copied::new("both-right", b"the right one"),
    );
    assert_eq!(
        face.allow("attachments\\both.txt", Operation::Create),
        Ok(())
    );
    std::thread::scope(|scope| {
        for file in [&left, &right] {
            let face = &face;
            scope.spawn(move || {
                assert_eq!(face.written("attachments\\both.txt", &file.0), Ok(()));
            });
        }
    });
    let held = read(&face, "attachments\\both.txt");
    assert!(
        held == b"the left one" || held == b"the right one",
        "{held:?}"
    );
    assert_eq!(
        face.list("attachments", Listing::Whole).expect("one").len(),
        1
    );
}

//! A real projection on a real Windows, read by the file system's own calls (ADR 5477).
//!
//! Each test makes a root of its own under the temporary directory, projects the five-page
//! annex into it, reads it with `std::fs` — which is every program's way in — and compares what
//! arrives with the core's answer for the same name. Needs the optional feature `Client-ProjFS`,
//! and says so by failing rather than passing quietly where it is missing.
#![cfg(windows)]
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

mod support;

use pdf_projfs::Projected;
use pdf_vfs::worker::{InProcessWorkers, Workers};
use pdf_vfs::{Config, ConfinedWorkers, MemoryBacking, Vfs};
use windows_projection::{Projection, Provider};

const FIVE_PAGES: &str = "PDF20_AN001-BPC.pdf";

type Journal = Arc<Mutex<Vec<String>>>;

/// A root nothing else uses, which must not exist yet.
fn root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("quorrafs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn started(
    name: &str,
    workers: Box<dyn Workers>,
) -> (PathBuf, Arc<Projected>, Projection, Journal) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc")
        .join(FIVE_PAGES);
    let bytes = std::fs::read(path).expect("a committed document");
    started_over(name, bytes, workers)
}

/// [`started`], over `bytes`.
fn started_over(
    name: &str,
    bytes: Vec<u8>,
    workers: Box<dyn Workers>,
) -> (PathBuf, Arc<Projected>, Projection, Journal) {
    let journal: Journal = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&journal);
    let face = Arc::new(Projected::new(
        Vfs::new(
            Box::new(MemoryBacking::new(FIVE_PAGES, bytes)),
            workers,
            Config::default(),
        ),
        Box::new(move |sentence: &str| {
            sink.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(sentence.to_owned());
        }),
    ));
    let root = root(name);
    let projection = Projection::start(&root, Arc::clone(&face) as Arc<dyn Provider>)
        .expect("a projection: is Client-ProjFS turned on?");
    (root, face, projection, journal)
}

fn stopped(root: &std::path::Path, face: &Projected, projection: Projection) {
    let forgotten = face.clear(root, &projection);
    drop(projection);
    forgotten.expect("every name is forgotten while the provider runs");
    std::fs::remove_dir_all(root).expect("the root is removed once the projection stops");
}

/// The root's listing and the first page's bytes, through the file system, against the core.
fn reads_as_the_core_answers(root: &std::path::Path, face: &Projected) {
    let mut listed: Vec<String> = std::fs::read_dir(root)
        .expect("the root lists")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let mut core: Vec<String> = face
        .vfs()
        .list("/")
        .expect("the core's root")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    listed.sort();
    core.sort();
    assert_eq!(listed, core);

    let page = face
        .vfs()
        .open("/pages/0001.pdf")
        .expect("the core's first page");
    let wanted = page
        .read(0, usize::try_from(page.len()).expect("small"))
        .to_vec();
    assert_eq!(
        std::fs::read(root.join("pages").join("0001.pdf")).expect("the first page reads"),
        wanted
    );
    assert_eq!(
        std::fs::read(root.join("PAGES").join("0001.PDF")).expect("and without regard to case"),
        wanted
    );
    assert_eq!(
        std::fs::metadata(root.join("pages").join("0002.pdf"))
            .expect("a page never read")
            .len(),
        face.vfs()
            .open("/pages/0002.pdf")
            .expect("the second page")
            .len()
    );
}

#[test]
fn a_projected_folder_reads_as_the_core_answers() {
    let (root, face, projection, _) = started("reads", Box::new(InProcessWorkers));
    reads_as_the_core_answers(&root, &face);
    stopped(&root, &face, projection);
}

#[test]
fn a_confined_worker_answers_the_projection() {
    // `Profile::Interpreter`'s start, on Windows: the worker is in its container under its job
    // before the projection's first question reaches it (ADR 5389). The layers are read back from
    // a worker started the way the face's are, since the face holds its workers behind the core.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc")
        .join(FIVE_PAGES);
    let bytes = pdf_syntax::FileBytes::from(std::fs::read(path).expect("a committed document"));
    let worker = ConfinedWorkers::start(
        &bytes,
        None,
        pdf_transform::Policy::default(),
        pdf_transform::Budget::default(),
        pdf_vfs::MachineFaces::Withheld,
        pdf_vfs::AnswerWithin::default(),
    )
    .expect("a confined worker starts");
    let confinement = worker.confinement();
    assert_eq!(
        confinement.system_calls,
        pdf_sandbox::lockdown::SystemCalls::Windows(pdf_sandbox::lockdown::WindowsLayers {
            app_container: true,
            win32k_refused: true,
            restricted_token: true,
            sole_process: true,
        }),
        "every layer, the container where this build directory grants it (ADR 5197)"
    );
    assert_eq!(
        confinement.address_space_limit,
        4 << 30,
        "an interpreter's ceiling is four times a decoder's"
    );
    drop(worker);

    let (root, face, projection, journal) =
        started("confined", Box::new(ConfinedWorkers::default()));
    reads_as_the_core_answers(&root, &face);
    let journal = journal.lock().expect("journal").clone();
    stopped(&root, &face, projection);
    assert!(journal.is_empty(), "{journal:?}");
}

/// `command` run by `cmd` in a process of its own: Windows asks the provider nothing about what
/// the provider's own process does in the root, so a write this test made itself would go
/// through unasked, and a person's never does.
fn elsewhere(command: &str) {
    use std::os::windows::process::CommandExt as _;
    // The outcome is read from the file system and the journal, not from `cmd`'s status, which
    // `del` leaves at zero whatever happened.
    let _ = std::process::Command::new("cmd")
        .arg("/c")
        .raw_arg(command)
        .output()
        .expect("cmd runs");
}

/// What this face does not make is refused before Windows acts, and a new file the core cannot
/// take stays the person's, outside the document, with its sentence (ADR 6749).
#[test]
fn every_write_the_face_does_not_make_is_refused_and_its_sentence_logged() {
    let (root, face, projection, journal) = started("writes", Box::new(InProcessWorkers));
    let page = |number: u32| root.join("pages").join(format!("{number:04}.pdf"));
    let core = |number: u32| {
        let handle = face
            .vfs()
            .open(&format!("/pages/{number:04}.pdf"))
            .expect("the core's page");
        handle
            .read(0, usize::try_from(handle.len()).expect("small"))
            .to_vec()
    };
    let path = |number: u32| page(number).display().to_string();

    elsewhere(&format!("ren \"{}\" first.pdf", path(2)));
    let text = root.join("text").join("0003.txt");
    elsewhere(&format!("echo x>>\"{}\"", text.display()));
    elsewhere(&format!("echo x>\"{}\"", path(6)));
    // Windows reports a new file's close after the fact, so the refusal is waited for.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !journal_says(&journal, "the copy was not written")
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    let journal = journal.lock().expect("journal").clone();
    let logged = |words: &str| journal.iter().any(|line| line.contains(words));
    let mut wrong = Vec::new();
    if std::fs::read(page(2)).ok() != Some(core(2))
        || root.join("pages").join("first.pdf").exists()
        || !logged("rename refused")
    {
        wrong.push("rename");
    }
    let derived = face.vfs().open("/text/0003.txt").expect("the core's text");
    if std::fs::read(&text).ok().as_deref() != Some(derived.bytes()) || !logged("write refused") {
        wrong.push("write");
    }
    // What is not a document stays in the folder, outside the document, until the projection is
    // cleared.
    if !page(6).exists()
        || !logged("the copy was not written")
        || face.vfs().names("/pages").expect("the pages").len() != 5
    {
        wrong.push("create");
    }
    assert!(wrong.is_empty(), "{wrong:?} with the journal {journal:?}");
    stopped(&root, &face, projection);
}

#[test]
fn a_changed_document_is_forgotten_and_read_again() {
    let (root, face, projection, _) = started("forget", Box::new(InProcessWorkers));
    std::fs::read(root.join("pages").join("0001.pdf")).expect("the first page reads");
    face.forget_all(&projection)
        .expect("every name is forgotten");
    // Forgotten means asked again: the listing and the bytes are the core's still.
    reads_as_the_core_answers(&root, &face);
    stopped(&root, &face, projection);
}

/// Whether a line of the journal holds `words`.
fn journal_says(journal: &Journal, words: &str) -> bool {
    journal
        .lock()
        .expect("journal")
        .iter()
        .any(|line| line.contains(words))
}

/// The names a directory of the projection lists, sorted.
fn listed(directory: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .expect("the directory lists")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// The core's bytes for `path`.
fn core_bytes(face: &Projected, path: &str) -> Vec<u8> {
    face.vfs()
        .open(path)
        .unwrap_or_else(|error| panic!("{path}: {error}"))
        .bytes()
        .to_vec()
}

/// The words the pages draw, read through the projection's own `text/` after `pages/` is listed
/// through the file system — which is the listing that renumbers the names (A1404).
fn words_through(root: &std::path::Path) -> Vec<String> {
    let pages = listed(&root.join("pages")).len();
    (1..=pages)
        .map(|page| {
            let path = root.join("text").join(format!("{page:04}.txt"));
            String::from_utf8(
                std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())),
            )
            .expect("text is UTF-8")
            .trim()
            .to_owned()
        })
        .collect()
}

/// RFC 0003 section 5.2's delete and copy, made by another program through the file system:
/// `del` of two names from one listing deletes the two pages the listing showed (A1404), and
/// `copy` under the name after the listing's last appends the copied page.
/// Windows reports a copy's close after it is made, so the core is asked until the page arrives,
/// and a deadline turns its absence into a failure.
#[test]
fn a_delete_and_a_copy_through_the_file_system_reach_the_document() {
    let (root, face, projection, journal) =
        started_over("copies", support::six_pages(), Box::new(InProcessWorkers));
    let pages = root.join("pages");
    assert_eq!(
        words_through(&root),
        ["one", "two", "three", "four", "five", "six"]
    );
    let second = core_bytes(&face, "/pages/0002.pdf");

    elsewhere(&format!(
        "del \"{}\" \"{}\"",
        pages.join("0002.pdf").display(),
        pages.join("0005.pdf").display()
    ));
    let source = std::env::temp_dir().join(format!("quorrafs-copied-{}.pdf", std::process::id()));
    std::fs::write(&source, &second).expect("the copy's source");
    elsewhere(&format!(
        "copy /B \"{}\" \"{}\"",
        source.display(),
        pages.join("0007.pdf").display()
    ));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while face.vfs().names("/pages").expect("the pages").len() != 5 {
        assert!(
            std::time::Instant::now() < deadline,
            "the copy never reached the document: {:?}",
            journal.lock().expect("journal")
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = std::fs::remove_file(&source);

    // What the binary's watching thread does when the generation moves.
    face.forget_all(&projection)
        .expect("every name is forgotten");
    assert_eq!(
        words_through(&root),
        ["one", "three", "four", "six", "two"],
        "the journal {:?}",
        journal.lock().expect("journal")
    );
    let journal = journal.lock().expect("journal").clone();
    stopped(&root, &face, projection);
    // A deletion's warning and an insertion's are the core's to say; a refusal is not expected.
    assert!(
        !journal
            .iter()
            .any(|line| line.contains("refused") || line.contains("not written")),
        "{journal:?}"
    );
}

/// A1532's replacement and the information dictionary's overwrite, made by another program
/// through the file system: `copy` onto `pages/0002.pdf` replaces the second page with the copied
/// one, and `copy` onto `meta/info.json` sets the entries it states. Windows asks each as a first
/// write into a projected file, and reports its close after it is made, so the generation is
/// waited for, and a deadline turns its absence into a failure.
#[test]
fn a_copy_onto_a_page_replaces_it_and_one_onto_the_information_sets_it() {
    let (root, face, projection, journal) =
        started_over("replaces", support::six_pages(), Box::new(InProcessWorkers));
    assert_eq!(
        words_through(&root),
        ["one", "two", "three", "four", "five", "six"]
    );
    let sixth = core_bytes(&face, "/pages/0006.pdf");
    let source =
        std::env::temp_dir().join(format!("quorrafs-replacing-{}.pdf", std::process::id()));
    std::fs::write(&source, &sixth).expect("the copy's source");
    let information =
        std::env::temp_dir().join(format!("quorrafs-information-{}.json", std::process::id()));
    std::fs::write(&information, br#"{"title": "a title the face wrote"}"#)
        .expect("the information's source");

    for (from, onto) in [
        (&source, root.join("pages").join("0002.pdf")),
        (&information, root.join("meta").join("info.json")),
    ] {
        let before = face.generation();
        elsewhere(&format!(
            "copy /B /Y \"{}\" \"{}\"",
            from.display(),
            onto.display()
        ));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while face.generation() == before {
            assert!(
                std::time::Instant::now() < deadline,
                "{} never reached the document: {:?}",
                onto.display(),
                journal.lock().expect("journal")
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        // What the binary's watching thread does when the generation moves.
        face.forget_all(&projection)
            .expect("every name is forgotten");
    }
    let _ = std::fs::remove_file(&source);
    let _ = std::fs::remove_file(&information);

    assert_eq!(
        words_through(&root),
        ["one", "six", "three", "four", "five", "six"],
        "the journal {:?}",
        journal.lock().expect("journal")
    );
    let stated = std::fs::read_to_string(root.join("meta").join("info.json"))
        .expect("the information reads");
    let journal = journal.lock().expect("journal").clone();
    stopped(&root, &face, projection);
    assert!(
        stated.contains("\"title\": \"a title the face wrote\""),
        "{stated}"
    );
    assert!(
        !journal
            .iter()
            .any(|line| line.contains("refused") || line.contains("not written")),
        "{journal:?}"
    );
}

/// A copy onto a page whose bytes are no document is refused only at its close, and the file is
/// discarded from the folder there and then: the name reads the page the document still holds,
/// not the file it did not take, without waiting for the projection to stop (ADR 6829).
#[test]
fn a_replacement_refused_at_its_close_leaves_the_page_readable() {
    let (root, face, projection, journal) =
        started_over("refused", support::six_pages(), Box::new(InProcessWorkers));
    assert_eq!(
        words_through(&root),
        ["one", "two", "three", "four", "five", "six"]
    );
    let second = core_bytes(&face, "/pages/0002.pdf");
    let source =
        std::env::temp_dir().join(format!("quorrafs-not-a-page-{}.txt", std::process::id()));
    std::fs::write(&source, b"plain text, not a PDF\n").expect("the copy's source");
    let onto = root.join("pages").join("0002.pdf");
    elsewhere(&format!(
        "copy /B /Y \"{}\" \"{}\"",
        source.display(),
        onto.display()
    ));
    let _ = std::fs::remove_file(&source);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !journal_says(&journal, "removed from the projection's folder") {
        assert!(
            std::time::Instant::now() < deadline,
            "the refusal never reached the log: {:?}",
            journal.lock().expect("journal")
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let read = std::fs::read(&onto).expect("the name reads");
    let words = words_through(&root);
    let journal = journal.lock().expect("journal").clone();
    stopped(&root, &face, projection);
    assert!(read == second, "the name reads its page: {journal:?}");
    assert_eq!(
        words,
        ["one", "two", "three", "four", "five", "six"],
        "{journal:?}"
    );
}

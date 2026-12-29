//! Each family of the policy's reads answers with its own typed error, and each error prints the
//! sentence the read returned when its error was a `String` (review 2315's E13, ADR 6510).
//!
//! The expected sentences are the format strings the reads held before they had a type, so a
//! sentence reworded or a refusal moved to another variant fails here by name.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::path::PathBuf;

use viewer_core::{Extraction, RestrictionPolicy};
use viewer_host::policy::CHOSEN_FILE_LIMIT;
use viewer_host::{
    ChooserRefusal, ExtractionRefusal, HandOverError, ImportRefusal, LAUNCHED_DOCUMENTS, Links,
    ReadRefusal, Scripts, Setting, SettingError, Settings,
};

/// A directory of this test's own, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("policy-errors-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a scratch directory");
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// A word on the command line that sets nothing names its setting and its word, in the sentence
/// the word's parser printed before.
#[test]
fn a_word_that_sets_nothing_is_its_settings_variant_in_the_same_sentence() {
    let refused = viewer_host::restrictions("", RestrictionPolicy::default())
        .expect_err("a person who typed --restrictions= meant something");
    assert_eq!(refused, SettingError::NoRestrictions);
    assert_eq!(
        refused.to_string(),
        "--restrictions= wants off, on, ask or warn, or an operation and one of them"
    );

    let refused = viewer_host::restrictions("copy:maybe", RestrictionPolicy::default())
        .expect_err("`maybe` is not a level");
    assert_eq!(
        refused,
        SettingError::NotALevel {
            word: "maybe".to_owned()
        }
    );
    assert_eq!(
        refused.to_string(),
        "--restrictions: \"maybe\" is not off, on, ask or warn"
    );

    let refused = viewer_host::restrictions("scribble:on", RestrictionPolicy::default())
        .expect_err("`scribble` is not an operation");
    assert_eq!(
        refused,
        SettingError::NotAnOperation {
            word: "scribble".to_owned()
        }
    );
    let operations: Vec<&str> = RestrictionPolicy::OPERATIONS
        .iter()
        .map(|operation| RestrictionPolicy::word(*operation))
        .collect();
    assert_eq!(
        refused.to_string(),
        format!(
            "--restrictions: \"scribble\" is not one of {}",
            operations.join(", ")
        )
    );

    let refused = viewer_host::links("sometimes").expect_err("not a level");
    assert_eq!(
        refused,
        SettingError::NoSuchWord {
            setting: Setting::Links,
            word: "sometimes".to_owned()
        }
    );
    assert_eq!(
        refused.to_string(),
        format!(
            "--links=sometimes: no such level. One of {}",
            Links::ALL.map(Links::as_str).join(", ")
        )
    );

    let refused = viewer_host::separations("maybe").expect_err("not a setting");
    assert_eq!(
        refused.to_string(),
        "--separations=maybe: no such setting. One of on, off"
    );
    let refused = viewer_host::scripts("always").expect_err("not a level");
    assert_eq!(
        refused.to_string(),
        format!(
            "--scripts always: no such level. One of {}",
            Scripts::ALL.map(Scripts::as_str).join(", ")
        )
    );

    let refused = viewer_host::policy::document_memo("lots").expect_err("not a number");
    assert_eq!(
        refused,
        SettingError::NotABudget {
            value: "lots".to_owned()
        }
    );
    assert_eq!(
        refused.to_string(),
        "--document-memo lots: not a budget. A whole number of mebibytes, 0 for none (64 where \
         the word is not typed)"
    );

    // The settings' own reader carries the parser's variant, which is the host's to act on.
    let mut settings = Settings::default();
    let refused = settings
        .take(&format!("{LAUNCHED_DOCUMENTS}maybe"))
        .expect_err("not a level");
    assert_eq!(
        refused,
        SettingError::NoSuchWord {
            setting: Setting::LaunchedDocuments,
            word: "maybe".to_owned()
        }
    );
    assert_eq!(settings, Settings::default(), "and nothing changed");
}

/// A file that was not read says whether the policy refused it or the file system did.
#[test]
fn a_file_that_was_not_read_is_the_refusal_that_stopped_it() {
    let scratch = Scratch::new("read");
    let directory = scratch.0.display().to_string();

    let refused = viewer_host::policy::read_chosen("").expect_err("nothing is named");
    assert!(matches!(refused, ReadRefusal::Unnamed), "{refused:?}");
    assert_eq!(
        refused.to_string(),
        "no file is named, so there is nothing to submit for this field"
    );

    let refused = viewer_host::policy::read_chosen(&directory).expect_err("a directory");
    assert!(matches!(&refused, ReadRefusal::NotAFile { path } if *path == scratch.0));
    assert_eq!(refused.to_string(), format!("{directory} is not a file"));

    let large = scratch.0.join("large.bin");
    std::fs::File::create(&large)
        .and_then(|file| file.set_len(CHOSEN_FILE_LIMIT + 1))
        .expect("a sparse file one byte over the limit");
    let refused =
        viewer_host::policy::read_chosen(&large.display().to_string()).expect_err("over the limit");
    assert!(
        matches!(refused, ReadRefusal::OverTheLimit { size, .. } if size == CHOSEN_FILE_LIMIT + 1)
    );
    assert_eq!(
        refused.to_string(),
        format!(
            "{} is {} bytes, over this program's {CHOSEN_FILE_LIMIT}-byte limit for a file-select \
             control",
            large.display(),
            CHOSEN_FILE_LIMIT + 1
        )
    );

    let missing = scratch.0.join("missing.pdf");
    let refused = viewer_host::policy::read_chosen(&missing.display().to_string())
        .expect_err("nothing there");
    let ReadRefusal::Unreadable { source, .. } = &refused else {
        panic!("{refused:?}");
    };
    assert_eq!(source.kind(), std::io::ErrorKind::NotFound);
    assert_eq!(
        refused.to_string(),
        format!("cannot read {}: {source}", missing.display())
    );

    let refused = viewer_host::open_chosen(&scratch.0).expect_err("a directory");
    assert!(
        matches!(refused, ReadRefusal::NotADocument { .. }),
        "{refused:?}"
    );
    assert_eq!(
        refused.to_string(),
        format!("{directory} is not a file, so there is no document to open")
    );
    let refused = viewer_host::open_chosen(&missing).expect_err("nothing there");
    let ReadRefusal::Unopenable { source, .. } = &refused else {
        panic!("{refused:?}");
    };
    assert_eq!(
        refused.to_string(),
        format!("cannot open {}: {source}", missing.display())
    );

    let refused = viewer_host::read_import(None, "data.fdf").expect_err("no directory");
    assert!(
        matches!(refused, ReadRefusal::Import(ImportRefusal::NoDirectory)),
        "{refused:?}"
    );
    assert_eq!(
        refused.to_string(),
        "the document is not in a known directory"
    );
}

/// An act the policy declines is its own variant, in the sentence it was said in before.
#[test]
fn an_act_the_policy_declines_is_its_variant() {
    let refused = viewer_host::may_choose_file(None).expect_err("no control");
    assert_eq!(refused, ChooserRefusal::NotAFileSelect);
    assert_eq!(
        refused.to_string(),
        "this field's value is its text rather than a file, so there is no file to choose for it \
         (ISO 32000-2 §12.7.5.3, Table 231 bit 21)"
    );

    assert_eq!(viewer_host::may_write_extracted(Extraction::Asked), Ok(()));
    let refused =
        viewer_host::may_write_extracted(Extraction::Fragment).expect_err("not a person's ask");
    assert_eq!(refused, ExtractionRefusal::Fragment);
    assert_eq!(
        refused.to_string(),
        "the address this document was opened with asked for this file and not a person, so it \
         was not written to disk — open it from the files panel to extract it (ISO 32000-2 \
         §O.2.1)"
    );
    let refused =
        viewer_host::may_write_extracted(Extraction::Activated).expect_err("not a person's ask");
    assert_eq!(refused, ExtractionRefusal::Activated);
    assert_eq!(
        refused.to_string(),
        "the annotation offers this file and asks for no copy on disk, so it was not written — \
         choose it in the files panel to save it (ISO 32000-2 §12.5.6.15)"
    );
}

/// A URI whose scheme is not handed over is refused before anything is started, by name.
#[test]
fn a_uri_that_is_not_handed_over_is_refused_by_name() {
    let refused = viewer_host::open_uri("file:///etc/passwd").expect_err("not a link scheme");
    assert!(
        matches!(&refused, HandOverError::NoScheme { uri } if uri == "file:///etc/passwd"),
        "{refused:?}"
    );
    let said = refused.to_string();
    assert!(said.contains("file:///etc/passwd"), "{said}");
    assert!(
        said.ends_with(
            " names no scheme this reader hands to another program (http, https, mailto)"
        ),
        "{said}"
    );
    assert!(matches!(
        viewer_host::handable_uri("javascript:alert(1)"),
        Err(HandOverError::NoScheme { .. })
    ));
}

/// What `read` answers, or a panic where it is still waiting after ten seconds: a named pipe with
/// no writer never opens, and a window that reads one is stopped until it is killed.
#[cfg(unix)]
fn answered_in_time<T: Send + 'static>(read: impl FnOnce() -> T + Send + 'static) -> T {
    let (said, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || said.send(read()));
    answer
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the read ends although nothing writes to the pipe")
}

/// §12.7.6.4's file is named by the document, so what this process holds for it is bounded before
/// a byte is read (`CLAUDE.md` principle 3), as a file the person chose is.
#[test]
fn an_imported_file_over_the_limit_is_refused_by_its_size() {
    let scratch = Scratch::new("import-size");
    std::fs::File::create(scratch.0.join("large.fdf"))
        .and_then(|file| file.set_len(CHOSEN_FILE_LIMIT + 1))
        .expect("a sparse file one byte over the limit");
    let refused =
        viewer_host::read_import(Some(&scratch.0), "large.fdf").expect_err("over the limit");
    assert!(
        matches!(refused, ReadRefusal::OverTheLimit { size, .. } if size == CHOSEN_FILE_LIMIT + 1),
        "{refused:?}"
    );
}

/// A document that names a pipe gets a refusal, not a window that waits for a writer.
#[cfg(unix)]
#[test]
fn an_imported_pipe_is_refused_rather_than_waited_for() {
    let scratch = Scratch::new("import-pipe");
    let made = std::process::Command::new("mkfifo")
        .arg(scratch.0.join("pipe.fdf"))
        .status()
        .expect("mkfifo runs");
    assert!(made.success());
    let directory = scratch.0.clone();
    let refused = answered_in_time(move || viewer_host::read_import(Some(&directory), "pipe.fdf"))
        .expect_err("a pipe is no file");
    assert!(
        matches!(refused, ReadRefusal::NotAFile { .. }),
        "{refused:?}"
    );
}

/// A PDF a link names is held to a bound of its own, and a file that is not a regular one is
/// refused before it is opened, whichever action names it.
#[test]
fn a_linked_document_is_bounded_as_an_import_is() {
    use viewer_core::Purpose;
    use viewer_host::policy::{LINKED_FILE_LIMIT, read_linked};

    let scratch = Scratch::new("linked");
    let large = scratch.0.join("large.pdf");
    std::fs::write(&large, b"%PDF-2.0\n").expect("a header");
    std::fs::OpenOptions::new()
        .write(true)
        .open(&large)
        .and_then(|file| file.set_len(LINKED_FILE_LIMIT + 1))
        .expect("a sparse file one byte over the limit");
    for purpose in [Purpose::RemoteDocument, Purpose::LaunchDocument] {
        let refused = read_linked(purpose, &large).expect_err("over the limit");
        assert!(
            matches!(refused, ReadRefusal::OverTheLimit { size, .. } if size == LINKED_FILE_LIMIT + 1),
            "{refused:?}"
        );
        let refused = read_linked(purpose, &scratch.0).expect_err("a directory");
        assert!(
            matches!(refused, ReadRefusal::NotAFile { .. }),
            "{refused:?}"
        );
    }

    let small = scratch.0.join("small.pdf");
    std::fs::write(&small, b"%PDF-2.0\nand the rest").expect("a small file");
    for purpose in [Purpose::RemoteDocument, Purpose::LaunchDocument] {
        let (file, bytes) = read_linked(purpose, &small).expect("a small file is read");
        assert_eq!(bytes, b"%PDF-2.0\nand the rest");
        assert_eq!(file.len(), bytes.len());
    }
}

/// §12.6.4.6's launched file that is no PDF is judged by its start and handed on by its path, so
/// a film larger than any bound is still launched and never read whole.
#[test]
fn a_large_launched_file_that_is_no_pdf_is_read_at_its_start_only() {
    use viewer_host::policy::{LINKED_FILE_LIMIT, read_linked};

    let scratch = Scratch::new("film");
    let film = scratch.0.join("film.mp4");
    std::fs::File::create(&film)
        .and_then(|file| file.set_len(LINKED_FILE_LIMIT + 1))
        .expect("a sparse file one byte over the limit");
    let (_, start) =
        read_linked(viewer_core::Purpose::LaunchDocument, &film).expect("its start is read");
    assert_eq!(start.len(), 1024);
}

/// The two routes a link's file is read by, on a pipe nothing writes to.
#[cfg(unix)]
#[test]
fn a_linked_pipe_is_refused_rather_than_waited_for() {
    use viewer_core::Purpose;

    let scratch = Scratch::new("linked-pipe");
    let pipe = scratch.0.join("pipe.pdf");
    let made = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .expect("mkfifo runs");
    assert!(made.success());
    for purpose in [Purpose::RemoteDocument, Purpose::LaunchDocument] {
        let pipe = pipe.clone();
        let refused = answered_in_time(move || {
            viewer_host::policy::read_linked(purpose, &pipe).map(|(_, bytes)| bytes)
        })
        .expect_err("a pipe is no file");
        assert!(
            matches!(refused, ReadRefusal::NotAFile { .. }),
            "{refused:?}"
        );
    }
}

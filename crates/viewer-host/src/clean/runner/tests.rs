//! The worker is the real one: `cargo build -p quorra-transform --bins` comes first.

use std::time::{Duration, Instant};

use pdf_transform::clean::Without;
use viewer_core::DocumentId;

use super::{Cleaner, Finished, command_line};
use crate::clean::{CopyTo, Copying};

const ONE_PAGE: &[u8] = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n\
    << /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R \
    /MediaBox [0 0 9 9] >>\nendobj\n4 0 obj\n(Ada)\nendobj\nxref\n0 5\n0000000000 65535 f \n\
    0000000009 00000 n \n0000000058 00000 n \n0000000115 00000 n \n0000000184 00000 n \n\
    trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n205\n%%EOF\n";

fn asked() -> CopyTo {
    CopyTo {
        document: DocumentId(7),
        place: "copy.pdf".into(),
        copying: Some(Copying::Clean(Without::default())),
    }
}

fn until_done(cleaner: &mut Cleaner) -> Finished {
    let begun = Instant::now();
    loop {
        if let Some(finished) = cleaner.collect() {
            return finished;
        }
        assert!(begun.elapsed() < Duration::from_mins(1), "it never ended");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The worker writes the copy, reads it again and says that nothing is left; the window is free for
/// the next one after.
#[test]
fn a_copy_is_made_in_the_worker() {
    let mut cleaner = Cleaner::default();
    assert_eq!(cleaner.interval(), None);
    cleaner
        .start(asked(), ONE_PAGE.to_vec().into(), None, None)
        .expect("started");
    assert!(cleaner.interval().is_some());
    let again = cleaner.start(asked(), ONE_PAGE.to_vec().into(), None, None);
    assert!(again.is_err(), "one at a time");
    let finished = until_done(&mut cleaner);
    assert_eq!(finished.document, DocumentId(7));
    let made = finished.made.expect("made").expect("not stopped");
    assert!(made.bytes.starts_with(b"%PDF-"));
    assert!(!made.bytes.windows(3).any(|three| three == b"Ada"));
    assert_eq!((made.before, made.files), (ONE_PAGE.len(), 0));
    assert_eq!(made.left, Vec::<String>::new());
    assert!(!cleaner.is_running());
}

/// Bytes that are no document make no copy, and the worker's reason comes back.
#[test]
fn no_document_is_no_copy() {
    let mut cleaner = Cleaner::default();
    cleaner
        .start(asked(), b"no document".to_vec().into(), None, None)
        .expect("started");
    let why = until_done(&mut cleaner).made.expect_err("no copy");
    assert_ne!(why, "");
}

/// A stop is a stop whether or not the copy was finished when it came.
#[test]
fn a_stopped_copy_is_none() {
    let mut cleaner = Cleaner::default();
    assert!(!cleaner.stop(), "nothing to stop");
    cleaner
        .start(asked(), ONE_PAGE.to_vec().into(), None, None)
        .expect("started");
    assert!(cleaner.stop());
    assert_eq!(until_done(&mut cleaner).made, Ok(None));
}

/// Each tick is its own flag, and the password goes by a descriptor and never in the words.
#[test]
fn the_ticks_are_flags() {
    let every = Without {
        notes: true,
        who_and_when: true,
        picture_dots: true,
    };
    assert_eq!(
        command_line(&Copying::Clean(every), true),
        [
            "clean",
            "--without-notes",
            "--without-who-and-when",
            "--smaller-pictures",
            "--password-fd",
            "3",
            "document.pdf",
            "-o",
            "copy.pdf"
        ]
    );
    assert_eq!(
        command_line(&Copying::Clean(Without::default()), false),
        ["clean", "document.pdf", "-o", "copy.pdf"]
    );
}

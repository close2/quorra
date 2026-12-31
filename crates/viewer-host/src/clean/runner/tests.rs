//! The worker is the real one: `cargo build -p quorra-transform --bins` comes first.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pdf_transform::Secret;
use pdf_transform::clean::Without;
use pdf_transform::redact::Obstacle;
use viewer_core::DocumentId;

use super::{Cleaner, Finished, command_line};
use crate::clean::{CopyTo, Copying};
use crate::list_dialogue::{ListAnswer, Typed};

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
        notes_and_fields: true,
        who_and_when: true,
        hidden_layers: true,
        picture_dots: true,
    };
    assert_eq!(
        command_line(&Copying::Clean(every), true),
        [
            "clean",
            "--without-notes",
            "--notes-into-pages",
            "--without-who-and-when",
            "--without-hidden-layers",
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

/// Two words on a page, and a mark over the first of them; `more` is in the content too.
fn marked(more: &str) -> Vec<u8> {
    use std::fmt::Write as _;

    let content = format!("BT {more} /F1 16 Tf 20 100 Td (Miller) Tj 0 60 Td (Dear) Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << /Font \
         << /F1 5 0 R >> >> /Annots [6 0 R] >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [18 95 82 112] /IC [0 0 0] >>".to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (object, number) in objects.iter().zip(1..) {
        offsets.push(out.len());
        write!(out, "{number} 0 obj\n{object}\nendobj\n").expect("a string takes it");
    }
    let table = out.len();
    out.push_str("xref\n0 7\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ").expect("the same");
    }
    write!(
        out,
        "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    )
    .expect("the same");
    out.into_bytes()
}

/// `bytes` made into the copy `copying` names, in the worker.
fn made(copying: Copying, bytes: Vec<u8>, password: Option<&str>) -> (Cleaner, Finished) {
    let mut cleaner = Cleaner::default();
    let to = CopyTo {
        copying: Some(copying),
        ..asked()
    };
    let password = password.map(|password| Secret::from(password.to_owned()));
    cleaner
        .start(to, bytes.into(), password, None)
        .expect("started");
    let finished = until_done(&mut cleaner);
    (cleaner, finished)
}

/// What was marked is gone from the new file, the account of it came back, and the new file is the one
/// *Open the New File* opens.
#[test]
fn what_is_marked_is_taken_out_in_the_worker() {
    let (cleaner, finished) = made(Copying::BlackedOut, marked(""), None);
    let bytes = finished.made.expect("made").expect("not stopped").bytes;
    let holds = |word: &[u8]| bytes.windows(word.len()).any(|part| part == word);
    assert!(!holds(b"Miller") && holds(b"Dear"));
    let [page] = finished.account.taken.as_slice() else {
        panic!("one page: {:?}", finished.account);
    };
    assert_eq!((page.page, page.places, page.letters), (1, 1, 6));
    assert_eq!(finished.account.sought, Some(1));
    assert_eq!(
        cleaner.new_file_of(DocumentId(7)),
        Some(PathBuf::from("copy.pdf"))
    );
    assert_eq!(cleaner.new_file_of(DocumentId(8)), None);
}

/// Text that clips cannot be cut for certain (ISO 32000-2 §9.3.6): no file, and the page is named.
#[test]
fn what_cannot_be_taken_out_is_no_file_and_has_its_page() {
    let (cleaner, finished) = made(Copying::BlackedOut, marked("7 Tr"), None);
    assert!(finished.made.is_err(), "{:?}", finished.made);
    assert_eq!(finished.account.kept, [(1, Obstacle::Letters)]);
    assert_eq!(cleaner.new_file_of(DocumentId(7)), None);
}

/// A document that opens with a password makes a new file that opens with the same one, and only so.
#[test]
fn the_new_file_keeps_the_password() {
    let secret = "a long password";
    let lock = crate::locked::chosen(&ListAnswer {
        ticked: vec![false; 4],
        row: 0,
        typed: Typed(
            [secret, secret, "", ""]
                .map(|line| Secret::from(line.to_owned()))
                .into(),
        ),
        other: false,
    })
    .expect("a password");
    let (_, locked) = made(Copying::Locked(lock), marked(""), None);
    let locked = locked.made.expect("made").expect("not stopped").bytes;
    let (_, finished) = made(Copying::BlackedOut, locked, Some(secret));
    let bytes = finished.made.expect("made").expect("not stopped").bytes;
    assert_eq!(finished.account.taken.len(), 1, "{:?}", finished.account);
    let limits = pdf_syntax::Limits::DEFAULT;
    assert!(pdf_syntax::Document::open_with_limits(bytes.clone(), limits).is_err());
    assert!(pdf_syntax::Document::open_with_password(bytes, limits, secret).is_ok());
}

/// The command line a person takes along makes the same copy and says no password, however the names are
/// written; a copy of another kind has none.
#[test]
fn a_copy_with_a_password_has_a_command_without_it() {
    let (first, second) = ("nineteen herons", "a heron at dawn");
    let lock = crate::locked::chosen(&ListAnswer {
        ticked: vec![true, false, false, false],
        row: 0,
        typed: Typed(
            [first, first, second, second]
                .map(|line| Secret::from(line.to_owned()))
                .into(),
        ),
        other: false,
    })
    .expect("two passwords");
    let mut cleaner = Cleaner::default();
    let to = CopyTo {
        document: DocumentId(7),
        place: PathBuf::from("/tmp/Ada's copy.pdf"),
        copying: Some(Copying::Locked(lock)),
    };
    cleaner
        .start(to, ONE_PAGE.to_vec().into(), None, None)
        .expect("started");
    assert!(until_done(&mut cleaner).made.expect("made").is_some());
    let line = cleaner
        .command_of(DocumentId(7), Path::new("/tmp/in.pdf"))
        .expect("a command");
    assert!(!line.contains("heron"), "{line}");
    assert!(
        line.starts_with("quorra-transform protect --owner --forbid "),
        "{line}"
    );
    if cfg!(not(windows)) {
        assert!(
            line.ends_with("'/tmp/in.pdf' -o '/tmp/Ada'\\''s copy.pdf'"),
            "{line}"
        );
    }
    assert_eq!(
        cleaner.command_of(DocumentId(8), Path::new("/tmp/in.pdf")),
        None
    );
}

/// A copy for two people opens with the key of each and with nobody else's, and one of them is asked not
/// to print it (ISO 32000-2 §7.6.5.3, Table 24).
#[test]
fn a_copy_for_people_opens_for_them() {
    use crate::for_people::{Choosing, Next};

    let handed_over = |name: &str| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../pdf-pki/tests/people")
            .join(name)
    };
    let told = crate::locked::Told::of(false, false, viewer_core::Allowed::Freely)
        .expect("nothing stands in the way");
    let viewer = viewer_core::Viewer::new(9, 9, 1.0);
    let mut choosing = Choosing::of(told, &viewer, None);
    choosing.add(&[handed_over("anna.cer"), handed_over("dora.cer")]);
    let ticked = |ticked: &[bool]| ListAnswer {
        ticked: ticked.to_vec(),
        ..ListAnswer::default()
    };
    // Oneself, Anna, Dora, and what each may do.
    let Next::Ask(choosing) = choosing.answered(&ticked(&[true, true, true, true])) else {
        panic!("who one is comes next")
    };
    let Next::Ask(choosing) = choosing.answered(&ListAnswer::default()) else {
        panic!("what Dora may do comes next")
    };
    let Next::Place(copying) = choosing.answered(&ticked(&[true, false, false, false])) else {
        panic!("the place comes next")
    };
    let (_, finished) = made(copying, marked(""), None);
    let bytes = finished.made.expect("made").expect("not stopped").bytes;
    let open = |name: &str| {
        let read = |ending| std::fs::read(handed_over(&format!("{name}.{ending}")));
        let key = pdf_syntax::RecipientKey::new(
            read("cer").expect("a certificate"),
            &read("key.der").expect("a key"),
        )
        .expect("they fit");
        let limits = pdf_syntax::Limits::DEFAULT;
        pdf_syntax::Document::open_with_recipient(bytes.clone(), limits, &key)
    };
    // The first way of holding printing back that the dialogue lists, and nothing of whoever made it.
    let prints = |name| {
        let document = open(name).expect("it opens");
        document.permissions().expect("it is encrypted").print
    };
    assert_ne!(prints("anna"), prints("dora"));
    assert!(open("ben").is_err());
}

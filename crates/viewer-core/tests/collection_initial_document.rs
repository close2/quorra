//! ISO 32000-2 §12.3.5.1: a collection's initial document is *presented*, not marked (ADR 3040).
//!
//! Table 153's `/D` is "[a] string that identifies an entry in the `EmbeddedFiles` name tree,
//! determining the document that shall be initially presented in the user interface", and the
//! clause's prose says that document "may be the container PDF or one of the embedded documents
//! as specified by the D key". Each of the four outcomes is driven through `viewer_core` here, and
//! each asserts which document's pages are on the screen: the container has one page and the
//! embedded PDF three, so the last `Event::Opened` says which is shown.

use std::fmt::Write as _;

use viewer_core::{Answer, Command, DocumentId, Event, Query, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);

fn assembled(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// A document of `pages` empty pages.
fn plain(pages: usize) -> Vec<u8> {
    let kids = (0..pages).fold(String::new(), |mut kids, index| {
        let _ = write!(kids, "{} 0 R ", index.saturating_add(3));
        kids
    });
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Count {pages} /Kids [{kids}] >>").into_bytes(),
    ];
    objects.extend(
        (0..pages).map(|_| b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec()),
    );
    assembled(&objects)
}

fn stream(body: &[u8]) -> Vec<u8> {
    let mut out =
        format!("<< /Type /EmbeddedFile /Length {} >>\nstream\n", body.len()).into_bytes();
    out.extend_from_slice(body);
    out.extend_from_slice(b"\nendstream");
    out
}

/// A one-page collection holding `a.pdf` (three pages) and `notes.txt`, with `initial` as the
/// collection dictionary's `/D` entry; `files` false leaves the `/EmbeddedFiles` tree empty.
fn collection(initial: &str, files: bool) -> Vec<u8> {
    collection_holding(initial, files, &plain(3))
}

/// [`collection`] with `a.pdf`'s bytes given.
fn collection_holding(initial: &str, files: bool, child: &[u8]) -> Vec<u8> {
    let names = if files {
        "(a.pdf) 5 0 R (notes.txt) 7 0 R"
    } else {
        ""
    };
    assembled(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [{names}] >> >> \
             /Collection << /Type /Collection {initial} >> >>"
        )
        .into_bytes(),
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
        stream(child),
        b"<< /Type /Filespec /F (a.pdf) /UF (a.pdf) /EF << /F 4 0 R >> >>".to_vec(),
        stream(b"not a PDF"),
        b"<< /Type /Filespec /F (notes.txt) /UF (notes.txt) /EF << /F 6 0 R >> >>".to_vec(),
    ])
}

/// The viewer after the open, the page count of the document on the screen (`None` where nothing
/// opened), and what was said.
fn opened(bytes: Vec<u8>) -> (Viewer, Option<usize>, Vec<String>) {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let shown = events.iter().rev().find_map(|event| match event {
        Event::Opened { pages, .. } => Some(*pages),
        _ => None,
    });
    let notes = events
        .iter()
        .flat_map(|event| match event {
            Event::Reported { notes, .. } => notes.clone(),
            _ => Vec::new(),
        })
        .collect();
    (viewer, shown, notes)
}

/// "If the D entry is missing or is not a valid byte string, the initial document shall be the
/// one that contains the collection dictionary."
#[test]
fn no_d_presents_the_container() {
    let (_, shown, _) = opened(collection("", true));
    assert_eq!(shown, Some(1), "the container's own page");
}

/// A `/D` naming an entry the tree holds presents that entry: its pages are on the screen, and
/// the panel goes on answering with the container's collection and files around it.
#[test]
fn a_d_naming_an_embedded_pdf_presents_it() {
    let (viewer, shown, notes) = opened(collection("/D (a.pdf)", true));
    assert_eq!(shown, Some(3), "the embedded document's pages: {notes:?}");
    let Answer::Collection { initial, .. } = viewer.query(Query::Collection) else {
        panic!("the panel still shows the collection");
    };
    assert_eq!(
        initial,
        pdf_model::collection::Initial::Embedded("a.pdf".to_owned())
    );
    let Answer::Attachments(files) = viewer.query(Query::Attachments) else {
        panic!("the panel still lists the collection's files");
    };
    let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, ["a.pdf", "notes.txt"]);
}

/// "If the D entry is a valid byte string that does not match any file in the `EmbeddedFiles` name
/// tree, the interactive PDF processor shall select the first item from the list of files to
/// display in its user interface" — `a.pdf`, first in the tree's order, and a PDF.
#[test]
fn a_d_naming_nothing_presents_the_first_item() {
    let (_, shown, notes) = opened(collection("/D (missing.pdf)", true));
    assert_eq!(shown, Some(3), "the first item's pages: {notes:?}");
}

/// "If no files exist in the name tree, the interactive PDF processor shall display an empty
/// preview window": nothing is presented, and the container stays.
#[test]
fn an_empty_tree_presents_nothing() {
    let (viewer, shown, _) = opened(collection("/D (missing.pdf)", false));
    assert_eq!(shown, Some(1));
    let Answer::Collection { initial, .. } = viewer.query(Query::Collection) else {
        panic!("a document with a /Collection answers with one");
    };
    assert_eq!(initial, pdf_model::collection::Initial::Empty);
}

/// A named document this program cannot open leaves the container's pages, and says why.
#[test]
fn a_d_naming_a_file_that_is_not_a_pdf_keeps_the_container_and_says_so() {
    let (_, shown, notes) = opened(collection("/D (notes.txt)", true));
    assert_eq!(shown, Some(1), "the container stays");
    assert!(
        notes
            .iter()
            .any(|note| note.contains("notes.txt") && note.contains("cannot be presented")),
        "the window says why: {notes:?}"
    );
}

/// An initial document that asks for §7.6.4.1's password is asked about under the container's
/// name, and presented once the host's retry brings the password with the container it opened.
///
/// §7.6.4.1: "If this authentication attempt fails, the interactive PDF processor should prompt
/// for a password." The wrong answers this names: a note that the child "cannot be presented"
/// where a prompt is owed, a retry that reopens the container, a wrong password that ends the
/// hold, and a different file sent under the same name answered with the child (ADR 8759). The
/// child is pdf.js's `issue6010_1.pdf`, one page under the user password `abc`, so the test is
/// skipped where that checkout is absent, as `remote_go_to.rs`'s is.
#[test]
fn an_initial_document_that_asks_for_a_password_is_asked_about() {
    let Ok(locked) = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/pdf.js/test/pdfs/issue6010_1.pdf"),
    ) else {
        return;
    };
    let container = collection_holding("/D (a.pdf)", true, &locked);
    let mut viewer = Viewer::new(400, 400, 1.0);
    let open = |viewer: &mut Viewer, bytes: &[u8], password: Option<&str>| -> Vec<Event> {
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: bytes.to_vec().into(),
                password: password.map(|typed| typed.to_owned().into()),
                fragment: None,
            })
            .collect()
    };
    let said = |events: &[Event]| -> Vec<String> {
        events
            .iter()
            .flat_map(|event| match event {
                Event::Reported { notes, .. } => notes.clone(),
                _ => Vec::new(),
            })
            .collect()
    };
    let asked = |events: &[Event]| {
        events.iter().any(
            |event| matches!(event, Event::PasswordRequired { document } if *document == DOCUMENT),
        )
    };

    let first = open(&mut viewer, &container, None);
    assert!(asked(&first), "a prompt is owed: {:?}", said(&first));
    assert!(
        said(&first)
            .iter()
            .any(|note| note.contains("\"a.pdf\"") && note.contains("asks for a password")),
        "{:?}",
        said(&first)
    );
    assert!(
        !said(&first)
            .iter()
            .any(|note| note.contains("cannot be presented")),
        "a document that wants a password is not one this reader cannot read"
    );

    let wrong = open(&mut viewer, &container, Some("wrong"));
    assert!(asked(&wrong), "a wrong password is asked about again");

    let right = open(&mut viewer, &container, Some("abc"));
    assert!(
        said(&right)
            .iter()
            .any(|note| note
                .contains("presenting the collection's initial document \"a.pdf\" first")),
        "the child is presented, not the container reopened: {:?}",
        said(&right)
    );

    // Another file sent under the container's name is that file, and the hold it ends is not
    // answered with the child.
    let mut viewer = Viewer::new(400, 400, 1.0);
    open(&mut viewer, &container, None);
    let other = open(&mut viewer, &plain(3), Some("abc"));
    let shown = other.iter().rev().find_map(|event| match event {
        Event::Opened { pages, .. } => Some(*pages),
        _ => None,
    });
    assert_eq!(shown, Some(3), "{:?}", said(&other));
}

/// §12.3.6's layouts show the collection's files by their pictures, and the panel lists the
/// collection's files while one of them is presented: so the picture asked for by a row's name is
/// the collection's file's (ADR 9771). The picture is Table 31's `/Thumb` of the file's first page.
#[test]
fn a_presented_file_of_a_collection_does_not_hide_the_others_pictures() {
    let child = assembled(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Thumb 4 0 R >>".to_vec(),
        b"<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
          /BitsPerComponent 8 /Length 1 >>\nstream\n0\nendstream"
            .to_vec(),
    ]);
    let (viewer, _, _) = opened(collection_holding("/D (a.pdf)", true, &child));
    let preview = |name: &str| viewer.query(Query::AttachmentPreview(name));
    assert!(
        matches!(preview("a.pdf"), Answer::Thumbnail(_)),
        "the collection's own file, whichever document is on the screen"
    );
    assert!(
        matches!(preview("notes.txt"), Answer::None),
        "a file that is no PDF has no picture"
    );
}

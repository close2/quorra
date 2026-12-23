//! `Query::Attachments` and `Query::ExternalFiles` answer the document's files and the files of the
//! page in view, so a page turn moves them and the viewer says so: ISO 32000-2 §14.13.4's `/AF` of
//! a page and §12.5.6.15's file attachment annotations (ADR 9766).

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, DocumentId, Edit, Event, PageTarget, Query, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);

/// Object 6, the file attachment annotation of page two in [`pages`]' document.
const CLIP: ObjectId = ObjectId::new(6, 0);

/// `objects`, numbered from 1 in order, as a file with §7.5.4's cross-reference table.
fn assembled(objects: &[&str]) -> Vec<u8> {
    use std::fmt::Write as _;

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(out.len());
        let _ = writeln!(out, "{number} 0 obj\n{object}\nendobj");
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Five pages: the second carries a file on an annotation, the fourth names one outside the
/// document in its own `/AF`, and the first, third and fifth carry nothing.
fn pages() -> Vec<u8> {
    let plain = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>";
    assembled(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 9 0 R 10 0 R] /Count 5 >>",
        plain,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Annots [6 0 R] >>",
        plain,
        "<< /Type /Annot /Subtype /FileAttachment /Rect [20 20 40 40] /F 4 /FS 7 0 R >>",
        "<< /Type /Filespec /F (notes.txt) /UF (notes.txt) /EF << /F 8 0 R >> >>",
        "<< /Type /EmbeddedFile /Length 5 >>\nstream\nhello\nendstream",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
         /AF [<< /Type /Filespec /F (beside.csv) /UF (beside.csv) /AFRelationship /Data >>] >>",
        plain,
    ])
}

/// A window on [`pages`]' document, on page one.
fn opened() -> Viewer {
    let mut viewer = Viewer::new(200, 200, 1.0);
    let moved = moves(
        &mut viewer,
        Command::Open {
            id: DOCUMENT,
            bytes: pages().into(),
            password: None,
            fragment: None,
        },
    );
    assert!(!moved, "a host asks for the list when the document opens");
    viewer
}

/// Whether handling `command` says that the files moved.
fn moves(viewer: &mut Viewer, command: Command) -> bool {
    viewer.handle(command).any(
        |event| matches!(event, Event::AttachmentsChanged { document } if document == DOCUMENT),
    )
}

/// The names the files panel would list: the embedded files, then those outside the document.
fn listed(viewer: &Viewer) -> Vec<String> {
    let Answer::Attachments(files) = viewer.query(Query::Attachments) else {
        return Vec::new();
    };
    let external = match viewer.query(Query::ExternalFiles) {
        Answer::ExternalFiles(external) => external.len(),
        _ => 0,
    };
    files
        .into_iter()
        .map(|file| file.name)
        .chain((0..external).map(|_| "outside".to_owned()))
        .collect()
}

#[test]
fn a_turn_to_or_from_a_page_that_carries_files_says_so() {
    let mut viewer = opened();
    assert_eq!(listed(&viewer), Vec::<String>::new());

    assert!(moves(&mut viewer, Command::GoTo(PageTarget::Next)));
    assert_eq!(listed(&viewer), ["notes.txt"], "page two's annotation");

    assert!(
        moves(&mut viewer, Command::GoTo(PageTarget::Next)),
        "leaving the page takes its file off the list"
    );
    assert_eq!(listed(&viewer), Vec::<String>::new());

    assert!(moves(&mut viewer, Command::GoTo(PageTarget::Next)));
    assert_eq!(listed(&viewer), ["outside"], "page four's own /AF");
}

#[test]
fn a_turn_between_pages_that_carry_none_says_nothing() {
    let mut viewer = opened();
    assert!(!moves(&mut viewer, Command::GoTo(PageTarget::Index(2))));
    assert!(!moves(&mut viewer, Command::GoTo(PageTarget::Last)));
    assert!(!moves(&mut viewer, Command::Scroll { dx: 0.0, dy: 0.0 }));
}

/// The annotation goes and its file with it, and an undo brings both back.
#[test]
fn deleting_the_annotation_that_carries_a_file_says_so() {
    let mut viewer = opened();
    viewer
        .handle(Command::GoTo(PageTarget::Next))
        .for_each(drop);
    assert!(moves(
        &mut viewer,
        Command::Edit(Edit::Delete { annotation: CLIP })
    ));
    assert_eq!(listed(&viewer), Vec::<String>::new());
    assert!(moves(&mut viewer, Command::Undo));
    assert_eq!(listed(&viewer), ["notes.txt"]);
}

/// The page is read again after an undo: it carried nothing when the reader arrived at it, and
/// carries its file when they leave.
#[test]
fn a_turn_after_an_undo_takes_the_file_that_came_back_off_the_list() {
    let mut viewer = opened();
    moves(&mut viewer, Command::GoTo(PageTarget::Next));
    moves(
        &mut viewer,
        Command::Edit(Edit::Delete { annotation: CLIP }),
    );
    moves(&mut viewer, Command::GoTo(PageTarget::Previous));
    moves(&mut viewer, Command::GoTo(PageTarget::Next));
    assert!(moves(&mut viewer, Command::Undo));
    assert_eq!(listed(&viewer), ["notes.txt"]);

    assert!(moves(&mut viewer, Command::GoTo(PageTarget::Previous)));
    assert_eq!(listed(&viewer), Vec::<String>::new());
}

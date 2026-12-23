//! A reader's `warn` level is heard whatever the document asked of the window's furniture (review
//! 2388 finding Y19, ADRs 3981 and 4062).
//!
//! Table 147's `/HideWindowUI` hides the status line every sentence goes to, so a warning said
//! there while it is hidden is a warning nobody reads, and a document that asks for it would turn
//! the reader's `warn` into `off`. Each test opens a document that asks for it, lets one act
//! through at `warn`, and holds that the act's warning is said and the status line is back.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use viewer_core::{Extraction, Purpose};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::{ActLevel, EmbeddedDocuments, LaunchedDocuments, MediaFiles, RemoteDocuments};

use super::{OwedKind, Window};

/// The words every `warn` level's sentence carries.
const UNASKED: &str = "without asking you first";

/// One empty page whose catalog asks for Table 147's `/HideWindowUI`.
fn hiding(path: &Path) {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /HideWindowUI true >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Resources << >> >>",
    ];
    std::fs::write(path, pdf(&objects)).expect("fixture");
}

/// A classic cross-reference file holding `objects`, the first of which is the catalog.
fn pdf(objects: &[&str]) -> String {
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        writeln!(
            pdf,
            "{} 0 obj\n{object}\nendobj",
            index.checked_add(1).expect("three fixture objects")
        )
        .expect("write");
    }
    let start = pdf.len();
    let size = objects.len().checked_add(1).expect("three fixture objects");
    write!(pdf, "xref\n0 {size}\n0000000000 65535 f \n").expect("write");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    pdf
}

/// A window on [`hiding`]'s document at `level`, its status line hidden as the catalog asked.
fn window(name: &str, level: ActLevel) -> (Window, PathBuf) {
    let path =
        std::env::temp_dir().join(format!("quorra-warning-{}-{name}.pdf", std::process::id()));
    hiding(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    window.state.restrictions = window.state.restrictions.with(level);
    let _ = window.take_owed();
    assert!(
        !window.state.presenting.chrome().window_ui,
        "the catalog's /HideWindowUI hides the status line"
    );
    (window, path)
}

/// Every sentence the window owes since it was last asked.
fn said(window: &mut Window) -> Vec<String> {
    let owed = window.take_owed();
    (0..owed.len())
        .filter(|index| owed.kind(*index) == Some(OwedKind::Said))
        .filter_map(|index| owed.text(index).ok().map(str::to_owned))
        .collect()
}

/// The status line is back and a sentence said since `window` was last asked carries the warning.
fn heard(window: &mut Window) {
    let said = said(window);
    assert!(
        said.iter().any(|line| line.contains(UNASKED)),
        "the warning is said: {said:?}"
    );
    assert!(
        window.state.presenting.chrome().window_ui,
        "the warning brought the hidden status line back: {said:?}"
    );
}

/// The request `document` makes for `purpose`.
fn wanted(document: viewer_core::DocumentId, purpose: Purpose) -> viewer_core::Wanted {
    viewer_core::Wanted {
        document,
        purpose,
        number: viewer_core::QuestionNumber::new(1),
    }
}

/// `--media-files=warn`: an embedded clip handed to the host.
#[test]
fn a_clip_handed_over_at_warn_shows_the_hidden_status_line() {
    let (mut window, pdf) = window("media", ActLevel::MediaFiles(MediaFiles::Warn));
    let document = window.state.documents.focused();
    window.media(
        document,
        Some("audio/wav"),
        viewer_core::Media::Embedded {
            name: "intro.wav".to_owned(),
            bytes: b"RIFF\x24\x00\x00\x00WAVEfmt ".to_vec(),
        },
        None,
    );
    let owed = window.take_owed();
    let written = (0..owed.len())
        .find(|index| owed.kind(*index) == Some(OwedKind::OpenFile))
        .and_then(|index| owed.text(index).ok().map(str::to_owned));
    let said: Vec<String> = (0..owed.len())
        .filter(|index| owed.kind(*index) == Some(OwedKind::Said))
        .filter_map(|index| owed.text(index).ok().map(str::to_owned))
        .collect();
    if let Some(directory) = written.as_deref().and_then(|path| Path::new(path).parent()) {
        std::fs::remove_dir_all(directory).expect("the clip's directory is removed");
    }
    assert!(
        said.iter().any(|line| line.contains(UNASKED)),
        "the warning is said: {said:?}"
    );
    assert!(
        window.state.presenting.chrome().window_ui,
        "the warning brought the hidden status line back: {said:?}"
    );
    let _ = std::fs::remove_file(pdf);
}

/// `--remote-documents=warn`: a remote go-to's file read and supplied.
#[test]
fn a_remote_document_supplied_at_warn_shows_the_hidden_status_line() {
    let (mut window, pdf) = window("remote", ActLevel::MediaFiles(MediaFiles::Open));
    window
        .state
        .restrictions
        .set(ActLevel::RemoteDocuments(RemoteDocuments::Warn));
    let other = format!("quorra-warning-{}-other.pdf", std::process::id());
    hiding(&std::env::temp_dir().join(&other));
    let document = window.state.documents.focused();
    let mut queue = VecDeque::new();
    window.needs_file(
        wanted(document, Purpose::RemoteDocument),
        other.clone(),
        false,
        &mut queue,
    );
    heard(&mut window);
    let _ = std::fs::remove_file(std::env::temp_dir().join(other));
    let _ = std::fs::remove_file(pdf);
}

/// `--launched-documents=warn`: a launched file that is not a PDF, handed to the host — whose
/// sentence also says that nobody was asked.
#[test]
fn a_launched_document_handed_over_at_warn_shows_the_hidden_status_line() {
    let (mut window, pdf) = window(
        "launched",
        ActLevel::LaunchedDocuments(LaunchedDocuments::Warn),
    );
    window
        .state
        .restrictions
        .set(ActLevel::RemoteDocuments(RemoteDocuments::Open));
    let notes = format!("quorra-warning-{}-notes.txt", std::process::id());
    std::fs::write(std::env::temp_dir().join(&notes), "plain words\n").expect("fixture");
    let document = window.state.documents.focused();
    let mut queue = VecDeque::new();
    window.needs_file(
        wanted(document, Purpose::LaunchDocument),
        notes.clone(),
        false,
        &mut queue,
    );
    heard(&mut window);
    let _ = std::fs::remove_file(std::env::temp_dir().join(notes));
    let _ = std::fs::remove_file(pdf);
}

/// `--embedded-documents=warn`: §O.2.1's `ef` opening an embedded PDF beside the document.
#[test]
fn an_embedded_document_opened_at_warn_shows_the_hidden_status_line() {
    let (mut window, pdf) = window(
        "embedded",
        ActLevel::EmbeddedDocuments(EmbeddedDocuments::Warn),
    );
    let inner =
        std::env::temp_dir().join(format!("quorra-warning-{}-inner.pdf", std::process::id()));
    hiding(&inner);
    let bytes = std::fs::read(&inner).expect("the fixture is read");
    let document = window.state.documents.focused();
    window.extracted(document, Extraction::Fragment, "inner.pdf", bytes, None);
    heard(&mut window);
    let _ = std::fs::remove_file(inner);
    let _ = std::fs::remove_file(pdf);
}

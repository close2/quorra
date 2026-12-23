//! Shift + A in the C library's window, end to end: the grant, the conversion in
//! `quorra-transform-worker`, the window's timer taking its end, and the file written beside the
//! document read back (ADRs 4441 and 4555, `doc/questions/A1751`).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use viewer_host::{Key, Modifiers};

use super::{OwedKind, Window};

/// The application note `doc/` ships, copied into a directory of the test's own so that the file
/// written beside it is this test's.
fn copied(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "quorra-window-archive-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("a directory");
    let path = directory.join("note.pdf");
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"),
        &path,
    )
    .expect("the application note is copied");
    path
}

/// Every sentence the window owes since it was last asked.
fn said(window: &mut Window) -> Vec<String> {
    let owed = window.take_owed();
    (0..owed.len())
        .filter(|&index| owed.kind(index) == Some(OwedKind::Said))
        .filter_map(|index| owed.text(index).ok().map(str::to_owned))
        .collect()
}

#[test]
fn shift_a_converts_in_the_worker_and_the_file_beside_the_document_reads_back() {
    super::worker_programs::require(&super::worker_programs::TRANSFORM);
    let path = copied("shift-a");
    let asked = viewer_host::archiving::chosen("2b:at-least-a-scan").expect("a shipped profile");
    let mut words = viewer_host::policy::Words::default();
    words.archive(Some(asked.clone()));
    let mut window = Window::open(&path, None, words).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let began = Instant::now();
    while window.state.anticipated.is_some() && began.elapsed() < Duration::from_mins(2) {
        window.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        window.state.anticipated.is_none(),
        "the document never opened"
    );
    let _ = said(&mut window);

    window.press(Key::A, Modifiers::SHIFT);
    assert!(
        window.state.converter.is_running(),
        "the grant started a conversion: {:#?}",
        said(&mut window)
    );
    // The window's own timer, as a caller's would turn it, until the conversion is taken.
    let mut sentences = Vec::new();
    let began = Instant::now();
    while window.state.converter.is_running() && began.elapsed() < Duration::from_mins(5) {
        window.tick();
        sentences.extend(said(&mut window));
        std::thread::sleep(Duration::from_millis(20));
    }
    sentences.extend(said(&mut window));
    assert!(!window.state.converter.is_running(), "{sentences:#?}");
    assert!(
        sentences
            .iter()
            .any(|line| line.contains(pdf_transform::confined::WORKER_PROGRAM)),
        "the window said where it converts: {sentences:#?}"
    );

    let beside = viewer_host::archiving::beside(&path, asked.target);
    let written = std::fs::read(&beside).expect("the converted file is beside the document");
    assert!(written.starts_with(b"%PDF-"), "{sentences:#?}");
    pdf_syntax::Document::open(written).expect("the converted file opens as a document");
    let _ = std::fs::remove_dir_all(path.parent().expect("a directory"));
}

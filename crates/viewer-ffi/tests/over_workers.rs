//! Who reads a caller's documents where it asked for workers: the worker in the folder it named, and
//! nobody where there is none (ADRs 11806, 11807, 11808).
//!
//! One test, because the folder is the whole process's.

use std::path::Path;
use std::time::Duration;

use viewer_ffi::{Session, Stated, Status, Window, workers_in};

#[path = "../../../tools/conformance/test-support/cargo_artifacts.rs"]
#[expect(dead_code, reason = "this test asks for a program and no library")]
mod cargo_artifacts;
use cargo_artifacts::Artifacts;

/// Long enough for a worker of a debug build on a busy machine.
const PATIENCE: Duration = Duration::from_mins(1);

fn a_viewer(patience: Duration) -> Result<Session, Status> {
    Session::confined((400, 500), 1.0, false, patience)
}

fn a_window(path: &Path) -> Result<Window, Status> {
    let mut stated = Stated::default();
    stated.confined(true, false, Duration::ZERO);
    Window::open_under(path, None, &stated)
}

#[test]
fn a_caller_that_asked_for_workers_has_them_or_is_told() {
    let note = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../doc/PDF20_AN001-BPC.pdf"
    ));
    let private = tempfile::tempdir().expect("a private directory");
    let artifacts = Artifacts::new(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")))
        .expect("the native Cargo profile is identified");
    let worker = artifacts
        .executable("viewer-confined", "pdf-view-worker", &[])
        .expect("the matching worker is built");
    let folder = private.path().join("workers");
    let empty = private.path().join("empty");
    for made in [&folder, &empty] {
        std::fs::create_dir(made).expect("a folder in the private directory");
    }
    let copied = folder.join(worker.file_name().expect("the worker has a name"));
    std::fs::copy(&worker, &copied).expect("the worker is copied");

    workers_in(Some(folder)).expect("the folder has one");
    assert_eq!(workers_in(Some(empty)), Err(Status::NoWorker));

    // The folder that was taken stands, and a caller without patience is told what is not yet known.
    let mut viewer = a_viewer(Duration::ZERO).expect("the folder before stands");
    assert_eq!(
        viewer.confinement(),
        Err(Status::NoAnswer),
        "nothing is open"
    );
    let _nothing_yet = viewer.open(
        1,
        std::fs::read(note).expect("the note is read"),
        None,
        None,
    );
    assert!(viewer.waits());
    assert_eq!(viewer.confinement(), Err(Status::NotYet));
    assert_eq!(viewer.reads().page_count(), Err(Status::NotYet));
    let heard = viewer.hear(PATIENCE);
    assert!(!heard.is_empty(), "the document opened");
    // The first question is answered with the next hearing.
    let _asks = viewer.reads().page_count();
    let _heard = viewer.hear(PATIENCE);
    assert_eq!(viewer.reads().page_count(), Ok(5));
    let line = viewer.confinement().expect("the worker runs");
    assert!(
        line.starts_with("the document is read in a process of its own: "),
        "{line}"
    );

    // A worker that is gone by the time it is started is missing, and by the same name.
    let mut late = a_viewer(PATIENCE).expect("the worker is there");
    std::fs::remove_file(&copied).expect("the worker is taken away");
    let _said = late.open(
        1,
        std::fs::read(note).expect("the note is read"),
        None,
        None,
    );
    assert_eq!(late.confinement(), Err(Status::NoWorker));
    assert_eq!(late.reads().page_count(), Err(Status::NoWorker));

    // None where it is looked for: refused by name, and nothing is read here instead.
    assert_eq!(a_viewer(PATIENCE).err(), Some(Status::NoWorker));
    assert_eq!(a_window(note).err(), Some(Status::NoWorker));
}

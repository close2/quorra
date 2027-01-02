//! The one check a test makes before it needs a worker program another package builds (trap 10,
//! ADR 4750).
//!
//! Cargo builds a package's own binaries for its integration tests and never another package's, so
//! a test of a window that plays a sound or converts a document runs against whatever
//! `pdf-media-worker` or `quorra-transform-worker` was last built in the target directory — or
//! against none. The production path says a missing worker in a sentence naming its build command,
//! but it says it to the window, asynchronously, and a test waiting for a picture or a converted
//! file heard nothing until its own deadline: 30 s in `viewer-host`, 120 s in the window tests. So
//! the test asks first, here, and a missing worker fails it at once with the program's name and the
//! command that builds it.
//!
//! The search is the production one: the variable that names the program, then
//! `pdf_sandbox::beside::program`'s places. Included by `#[path]` in a crate that depends on
//! `pdf-sandbox` (a dev-dependency where nothing else needs it).

#![allow(
    dead_code,
    reason = "each including test spawns the workers it needs, and a #[path] module is compiled \
              per crate"
)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a missing worker is said at once and loudly, which is the check's whole \
              point; `allow` rather than `expect` because the including crates' lint sets differ"
)]

use std::path::PathBuf;

/// A worker program another package builds.
pub(super) struct Worker {
    /// Its file name, without the platform's executable suffix.
    pub(super) program: &'static str,
    /// The environment variable that names it instead of the search.
    pub(super) variable: &'static str,
    /// The package whose `--bins` build makes it.
    pub(super) package: &'static str,
}

/// `pdf-sandbox-worker`, which decodes a page's `JPXDecode` and `JBIG2Decode` pictures confined.
pub(super) const SANDBOX: Worker = Worker {
    program: "pdf-sandbox-worker",
    variable: "PDF_SANDBOX_WORKER",
    package: "pdf-sandbox",
};

/// `pdf-media-worker`, which decodes every sound and every clip a window plays (RFC 0015).
pub(super) const MEDIA: Worker = Worker {
    program: "pdf-media-worker",
    variable: "PDF_MEDIA_WORKER",
    package: "pdf-media-worker",
};

/// `quorra-transform-worker`, which runs an archival conversion confined (ADR 4553).
pub(super) const TRANSFORM: Worker = Worker {
    program: "quorra-transform-worker",
    variable: "QUORRA_TRANSFORM_WORKER",
    package: "quorra-transform",
};

/// `quorra-transform`, the command line itself, for a line a window gives a person to run (ADR 11697).
pub(super) const TRANSFORM_PROGRAM: Worker = Worker {
    program: "quorra-transform",
    variable: "QUORRA_TRANSFORM",
    package: "quorra-transform",
};

/// `pdf-difference-worker`, which compares two versions of a document, or two documents (ADRs 11435, 11693).
pub(super) const DIFFERENCE: Worker = Worker {
    program: "pdf-difference-worker",
    variable: "PDF_DIFFERENCE_WORKER",
    package: "pdf-difference-worker",
};

/// `pdf-view-worker`, which holds a confined window's document, interpreter and rasteriser (ADR
/// 0713, ADR 5005).
pub(super) const VIEW: Worker = Worker {
    program: "pdf-view-worker",
    variable: "PDF_VIEW_WORKER",
    package: "viewer-confined",
};

/// `pdf-script-worker`, which runs a document's scripts confined (ADR 1609); only its `engine`
/// feature builds the program, so the package names the feature its build needs.
pub(super) const SCRIPT: Worker = Worker {
    program: "pdf-script-worker",
    variable: "PDF_SCRIPT_WORKER",
    package: "pdf-script-worker --features engine",
};

/// Where `worker` is, or a panic naming it and the command that builds it.
///
/// # Panics
///
/// Where the variable names no file, or the program is in none of the places the production search
/// looks: the failure the test would otherwise have reached by its deadline, said at once.
pub(super) fn require(worker: &Worker) -> PathBuf {
    let Worker {
        program,
        variable,
        package,
    } = worker;
    if let Some(named) = std::env::var_os(variable) {
        let named = PathBuf::from(named);
        assert!(
            named.is_file(),
            "{variable} names `{}`, which is no file: the worker program `{program}` this test \
             spawns is not there (trap 10)",
            named.display()
        );
        return named;
    }
    let executable = std::env::current_exe().expect("a test can say where its executable is");
    let name = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    pdf_sandbox::beside::program(&executable, &name).unwrap_or_else(|| {
        panic!(
            "the worker program `{program}` this test spawns is not built beside {}: build it \
             with `cargo build -p {package} --bins` under this run's profile and target \
             directory, or name it in {variable} (trap 10)",
            executable.display()
        )
    })
}

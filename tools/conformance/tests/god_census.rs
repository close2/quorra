//! `tools/god-census.py`'s types table keys a type by the file that defines it, so two types that
//! share a name are two rows (review 2312's A09). Its `--self-test` plants a crate holding two
//! `struct Walk`s in two modules, one with an `impl` in a child module's file, and asserts a row for
//! each with the child's methods counted to its parent's type.
//!
//! It lives here for the reason `cache_census.rs` does: this crate's gates read the repository's
//! own files, and a census broken by an edit should fail a round before the census is read.

#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot run `python3` over its own tools directory has not \
              found a defect, and reporting that as one would be worse than stopping"
)]

use std::path::Path;
use std::process::Command;

fn repository_root() -> &'static Path {
    // `CARGO_MANIFEST_DIR` is `<root>/tools/conformance`, so two levels up is the root. This
    // cannot fail for a crate that is in the workspace, which is the only way this test runs.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

#[test]
fn two_types_of_one_name_are_two_rows_of_the_god_census() {
    let output = Command::new("python3")
        .args(["-I", "-B"])
        .arg(repository_root().join("tools/god-census.py"))
        .arg("--self-test")
        .current_dir(repository_root())
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("python3 runs tools/god-census.py");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "tools/god-census.py --self-test failed ({}):\n{stdout}\n{stderr}",
        output.status
    );
    assert!(
        stdout.contains("every case holds"),
        "tools/god-census.py --self-test exited 0 without its closing line:\n{stdout}\n{stderr}"
    );
}

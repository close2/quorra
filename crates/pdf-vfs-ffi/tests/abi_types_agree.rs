//! `include/quorra_vfs.h`'s prototypes and structure against the library's, by type and by layout.
//!
//! `header_and_library_agree.rs` checks names and constants; this file checks that each prototype
//! states the types the Rust function takes and that the C compiler lays `quorra_vfs_attributes`
//! out as Rust does (review 2342's H07, ADR 8760). The reading is `viewer-ffi`'s, shared through
//! `#[path]` because the two headers are written, and drift, the same way.

#![expect(
    clippy::expect_used,
    reason = "test code: a source file that cannot be read must fail loudly rather than pass by \
              doing nothing"
)]

#[path = "../../viewer-ffi/tests/support/abi_agreement.rs"]
mod abi_agreement;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use pdf_vfs_ffi::abi::PdfvfsAttributes;

/// Each `typedef` the header declares and the Rust type behind it.
const TYPEDEFS: &[(&str, &str)] = &[
    ("quorra_vfs_mount", "Mount"),
    ("quorra_vfs_listing", "Listing"),
    ("quorra_vfs_file", "File"),
    ("quorra_vfs_commit", "Commit"),
    ("quorra_vfs_refusal", "Refusal"),
    ("quorra_vfs_consultation", "Consultation"),
    ("quorra_vfs_attributes", "PdfvfsAttributes"),
];

/// A width, a signedness, a pointer's depth or its constness stated one way in the header and
/// another in the library is a plugin reading the wrong bytes through a prototype that compiles.
#[test]
fn every_prototype_states_the_types_the_library_takes() {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let header = std::fs::read_to_string(crate_root.join("include/quorra_vfs.h"))
        .expect("this crate has a header");
    let source =
        std::fs::read_to_string(crate_root.join("src/abi.rs")).expect("this crate has an abi");
    let typedefs: BTreeMap<&str, &str> = TYPEDEFS.iter().copied().collect();
    let declared = abi_agreement::prototypes(&header, "quorra_vfs_", &typedefs);
    let defined = abi_agreement::exported_signatures(&source);
    assert_eq!(
        declared.len(),
        defined.len(),
        "both readers find every function"
    );
    let differing = abi_agreement::disagreements(&declared, &defined);
    assert!(differing.is_empty(), "{}", differing.join("\n"));
}

/// The first of `$CC`, `cc` and `gcc` that answers `--version`.
fn compiler() -> Option<String> {
    let named = std::env::var("CC").ok();
    named
        .iter()
        .map(String::as_str)
        .chain(["cc", "gcc"])
        .find(|candidate| {
            Command::new(candidate)
                .arg("--version")
                .output()
                .is_ok_and(|output| output.status.success())
        })
        .map(str::to_owned)
}

/// A field reordered or widened on one side is a `stat` answer read at the wrong offsets.
#[test]
fn the_attributes_are_laid_out_by_the_compiler_as_rust_lays_them_out() {
    let Some(cc) = compiler() else {
        println!("skipped: no C compiler on this machine");
        return;
    };
    let layouts = [layout!(
        "quorra_vfs_attributes",
        PdfvfsAttributes,
        [kind, has_size, size]
    )];
    let private = tempfile::tempdir().expect("a private directory");
    let compiled = abi_agreement::compiled_lines(
        &cc,
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("include"),
        "quorra_vfs.h",
        &layouts,
        private.path(),
    );
    abi_agreement::assert_layouts_agree(&compiled, &layouts);
}

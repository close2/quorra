//! The `assembly` fuzz target's crashers, each kept as the file it is (`CLAUDE.md` principle 3;
//! ADR 7661). The property is the target's: a verb that answers `Ok` hands on files that re-open,
//! each with a catalog (ISO 32000-2 §7.7.2) wherever its source had one.

#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::path::Path;

use pdf_syntax::{Document, Limits};
use pdf_transform::update::{Edit, InfoEntry, UpdatePlan};
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Refusal, Source, apply};

/// The crasher's bytes.
fn fuzzed(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fuzzed")
            .join(name),
    )
    .expect("the crasher is in the tree")
}

/// `edit` applied to `bytes`, given as both sources: every file written, or the refusal.
fn updated(bytes: &[u8], edit: Edit) -> Result<Vec<Vec<u8>>, Refusal> {
    let sinks = MemorySinks::new();
    let plan = Plan::Update(UpdatePlan {
        source: 0,
        edit,
        names: "out.pdf".parse().expect("a pattern"),
    });
    let sources = [Source::new(bytes.to_vec()), Source::new(bytes.to_vec())];
    apply(
        &plan,
        &sources,
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )?;
    Ok(sinks
        .into_outputs()
        .into_iter()
        .map(|(_, out)| out)
        .collect())
}

/// Whether `bytes` opens under the window's limits with a catalog that is a dictionary.
fn enterable(bytes: Vec<u8>) -> bool {
    Document::open_with_limits(bytes, Limits::DEFAULT).is_ok_and(|read| read.catalog().is_ok())
}

#[test]
fn an_update_over_a_file_whose_root_names_no_dictionary_is_no_less_enterable() {
    // Both files' `1 0 obj` holds bytes no parser reads as a dictionary, so neither source has a
    // catalog. §7.5.6 keeps those bytes as they are and copies `/Root` into the new trailer, so
    // the written file is exactly as enterable as its source: opened, and with no catalog.
    for name in [
        "catalog-by-repair-information.pdf",
        "catalog-by-repair-information-2.pdf",
    ] {
        let bytes = fuzzed(name);
        assert!(
            !enterable(bytes.clone()),
            "{name}: the source has a catalog"
        );
        let outputs = updated(
            &bytes,
            Edit::SetInformation {
                entries: vec![InfoEntry {
                    key: "Title".to_owned(),
                    value: Some("assembly".to_owned()),
                }],
            },
        )
        .unwrap_or_else(|refusal| panic!("{name}: refused: {refusal}"));
        for output in outputs {
            assert!(
                Document::open_with_limits(output, Limits::DEFAULT).is_ok(),
                "{name}: the update does not re-open"
            );
        }
    }
}

#[test]
fn an_insertion_over_a_catalog_read_by_its_header_writes_a_file_with_that_catalog() {
    // The newest section's entry for the catalog, object 1, has no `n` or `f` (§7.5.4), so the
    // source reaches its catalog only by the object's own header. Object 11's stream states a
    // `/Length` `endstream` does not confirm and has no `endstream` after it, so a header scan of
    // the source steps over nothing; the update appends objects that end in `endstream`, and the
    // scan of the written file must still not run object 11's data across the source's section
    // (§7.5.6) and over the catalog's header. The file written is entered through that catalog.
    let bytes = fuzzed("catalog-by-repair-insertion.pdf");
    assert!(enterable(bytes.clone()), "the source has a catalog");
    let outputs = updated(&bytes, Edit::InsertPages { from: 1, at: 2 })
        .unwrap_or_else(|refusal| panic!("refused: {refusal}"));
    assert!(!outputs.is_empty(), "the insertion wrote a file");
    for output in outputs {
        let read = Document::open_with_limits(output, Limits::DEFAULT).expect("re-opens");
        assert!(
            read.catalog().is_ok(),
            "the insertion wrote a file with no catalog"
        );
        assert_eq!(
            pdf_model::Pages::new(&read).len(),
            2,
            "the inserted page is in the tree"
        );
    }
}

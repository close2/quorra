//! The Arlington PDF Model as static tables: what ISO 32000-2 says each object type holds.
//!
//! This crate is a description, and it validates nothing: it answers what the model says about a
//! type or a key, and a caller that holds a document decides what to do with the answer. Its
//! consumer is `pdf-archive`'s version survey, which walks a file as the model's typed links
//! direct and asks each key and name value when it entered PDF; `pdf-model`'s
//! `integer_entry_census` example reads it too. No document is checked against these tables.
//!
//! The Arlington PDF Model (`doc/arlington-pdf-model`, a pinned submodule) describes every
//! object type in ISO 32000-2 as tab-separated data: permitted keys, their types, whether
//! they are required, the version each appeared in, and how object types link together.
//!
//! `build.rs` turns that data into `static` Rust tables. Hand-writing the object model would
//! mean thousands of entries no reviewer could audit against the specification; generated
//! tables keep it reviewable as *data*. See `doc/adr/0003-arlington-generated-validation.md`,
//! whose title names the use the tables were built for, and ADR 9216 for what they are today.
//!
//! # Startup cost is zero
//!
//! The tables are `static`, so they live in the binary's read-only data. Nothing is parsed
//! or allocated at startup, which `CLAUDE.md` principle 2 requires.
//!
//! # What is and is not interpreted
//!
//! Structure is fully modelled: keys, types, links, versions, inheritance, and
//! unconditional requirement. Arlington's `fn:` predicate language is **not** evaluated —
//! those cells are carried verbatim so a caller can report that it cannot decide, rather
//! than guessing. Guessing either way is a bug: assuming a conditionally-required key is
//! optional accepts invalid files, and assuming it is required rejects valid ones.
//!
//! Predicates appear in the `Required`, `IndirectReference`, `PossibleValues` and `SpecialCase`
//! cells of some key rows; the rest of the structure — the great majority — is exact. [`KEY_COUNT`]
//! is the number of key rows, and a cell column's predicates are counted by
//! `for f in doc/arlington-pdf-model/tsv/2.0/*.tsv; do tail -n +2 "$f"; done |
//! awk -F'\t' -v c=<column> '$c ~ /fn:/' | wc -l`, with `c` the column of the TSV header
//! (5 `Required`, 6 `IndirectReference`, 9 `PossibleValues`, 10 `SpecialCase`).
//!
//! ```
//! # use pdf_spec::{Requirement, object};
//! let catalog = object("Catalog").expect("the model defines Catalog");
//! let pages = catalog.key("Pages").expect("a catalogue has a page tree");
//! assert_eq!(pages.required, Requirement::Always);
//! ```

#![forbid(unsafe_code)]

mod item;
mod model;

pub use item::{Item, items};
pub use model::{
    Availability, GatedColumn, GatedItem, Indirectness, KeyPattern, KeySpec, ObjectSpec, PdfType,
    Requirement, TypeAlternative, TypeGate, Version,
};

// The generated tables. Kept in a private module so that only the curated API below is
// public, rather than whatever shape the generator happens to emit.
mod generated {
    use super::model::{
        Availability, GatedColumn, GatedItem, Indirectness, KeyPattern, KeySpec, ObjectSpec,
        PdfType, Requirement, TypeAlternative, TypeGate, Version,
    };

    include!(concat!(env!("OUT_DIR"), "/arlington.rs"));
}

pub use generated::{GATED, KEY_COUNT, OBJECT_COUNT, OBJECTS};

/// Looks up an object definition by its Arlington name.
///
/// Names are Arlington's own, which are the TSV filenames: `Catalog`, `PageObject`,
/// `ArrayOfDecodeParams`. They are not always the PDF `/Type` value, because the model
/// distinguishes structures the specification describes in one table.
///
/// Binary search over a table sorted at generation time, so this is logarithmic and
/// allocation-free.
#[must_use]
pub fn object(name: &str) -> Option<&'static ObjectSpec> {
    OBJECTS
        .binary_search_by(|candidate| candidate.name.cmp(name))
        .ok()
        .and_then(|index| OBJECTS.get(index))
}

/// Every item of one key's row that a `fn:SinceVersion` predicate gates, in both columns.
///
/// Empty for a key whose every link and value is as old as the key. A binary search over
/// [`GATED`], which is sorted by object and key at generation time.
#[must_use]
pub fn gated(object: &str, key: &str) -> &'static [GatedItem] {
    let start = GATED.partition_point(|item| (item.object, item.key) < (object, key));
    let end = GATED.partition_point(|item| (item.object, item.key) <= (object, key));
    GATED.get(start..end).unwrap_or(&[])
}

/// Returns every object definition whose name starts with `prefix`.
///
/// Useful for exploring the model: `prefix("ArrayOf")` enumerates the array types.
pub fn with_prefix(prefix: &'static str) -> impl Iterator<Item = &'static ObjectSpec> {
    OBJECTS
        .iter()
        .filter(move |spec| spec.name.starts_with(prefix))
}

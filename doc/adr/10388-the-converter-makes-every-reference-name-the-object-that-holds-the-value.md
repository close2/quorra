# 10388 — The converter makes every reference name the object that holds the value

Status: accepted, 2026-12-26. ISO 32000-2 §7.3.10. Code: `crates/pdf-archive-convert/src/numbered.rs` and `numbered/links.rs`;
`named`, `every_page` in `crates/pdf-archive/src/lib.rs`; `placed_at_the_value` and `cuts_at_the_value` in `crates/pdf-archive/src/repairs.rs`.
Tests: `crates/pdf-archive-convert/tests/archive_chains.rs`. Builds on ADR 10362 (`Document::place_of`) and ADR 9853 (the numbering).

## Context

An object may be only a reference to another (§7.3.10), and the two are equivalent wherever a value is asked for. The readers follow such a chain. The
converter finds an object by its number, in about 260 places: it takes the reference as written, looks at the object of that number, and files its edit
there. Where the number is a link it finds no dictionary. The repair is passed over or the document refused, and an edit is filed under an object nobody
else reads. Of 174 files, one for each rule, 67 to 84 came out otherwise under each shipped profile once every reference was a chain. The validator
judged 71 of them otherwise: it named the link as the place, counted one object as two, or saw no breach.

## Decision

**The question is asked once.** Before anything is decided the converter writes the source again with each reference naming the object that holds its
value. It does this in the pass that already gives written-in dictionaries a number, so no rewrite after it meets a link, and none has to ask. An object
that was only a link and is named by nothing is written as null. The trailer is the update's to write and names the catalog and the information
dictionary as it did, so where it names a link the value moves to the link's number.

**What reads the source itself asks `Document::place_of`**: the signatures, the version history, the derived and the rebuilt documents.

**The validator does not write, so it asks where it reads.** `crate::named` answers which object a value names, `every_page` gives each page the number of
the object that holds it, and the log's repairs and cuts are placed at the value. Two links to one object are one place.

A source that conforms is copied as it is, links and all.

## Alternatives

A helper called at each of the places was tried first in the validator, where there is no other way. In the converter it leaves the next rewrite to
remember it, and a test that finds the omission only where somebody wrote the file for it.

## Consequences

`archive_chains.rs` holds it: for every rule of the validator one small file that fails it, converted under every shipped profile as it is and with every
reference a chain of one or two links. The outcome, the report and the archive must agree but for the numbers. Five rules are about the bytes a file is
written in and have no such file; the test names them with the reason.

The validator's reading of the structure tree (`pdf_model::structure`) still gives a consumer the number a value names. The validator follows it; the
viewer's accessibility tree does not.

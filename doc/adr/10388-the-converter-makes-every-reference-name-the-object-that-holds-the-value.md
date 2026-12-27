# 10388 — The converter makes every reference name the object that holds the value

Status: accepted, 2026-12-26. ISO 32000-2 §7.3.10. Code: `crates/pdf-archive-convert/src/numbered.rs` with `numbered/links.rs` and
`numbered/read_back.rs`; `named`, `every_page` in `crates/pdf-archive/src/lib.rs`; `placed_at_the_value` and `cuts_at_the_value` in `crates/pdf-archive/src/repairs.rs`.
Tests: `crates/pdf-archive-convert/tests/archive_chains.rs`, `tests/archive/numbered.rs`,
`crates/pdf-archive/tests/file_structure_rows.rs`. Builds on ADR 10362 (`Document::place_of`) and ADR 9853 (the numbering).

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

**Four things name an object without a reference this pass can write**: the trailer, the encryption dictionary, an object stream's own entries and the
entries of a stream that cannot be decrypted. What each of them names is asked of it by name, and a link that is named so, or that such a link leads
through, stays a link. No link that is still named is written as null. §7.5.7 lets an object stream's `/N` and `/First` be references, and §7.3.8.2 a `/Length`.

**What is written is read back and compared by value** (`read_back::holds`): §7.3.3 makes `2.0` and `2` one number where an integer is read, §7.3.9 makes a
null entry an absent one, and a stream's `/Length` says how it is stored. An update that does not read back alike is replaced by the file written whole, and
so is one over a source whose cross-reference table had to be rebuilt.

**A chain past the reader's bound** of 64 is read as null, and the report of the conversion says so. The rewritten source no longer holds it, so the cut
found in the source is carried over.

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

**The cost**, measured on ITU-T H.264 (15.5 MB, 114 684 objects, no link among them), in an unoptimised build: 0.30 s to follow every reference and 0.39 s
for the walk that numbers, where one check of the same document takes 14.5 s. A conversion checks at least twice, so the two are under three hundredths of it. A document
that holds a link pays for the copy as well, written, opened and compared object by object; that was not measured.

A repair of a link's own definition, an entry that places it wrongly or the reference it consists of inside an object stream, stays at the link in the
validator's report: there the link is what is wrong.

The validator's reading of the structure tree (`pdf_model::structure`) still gives a consumer the number a value names. The validator follows it; the
viewer's accessibility tree does not.

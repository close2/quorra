# 10335 — A writer puts nothing over what it did not read

Status: accepted, 2026-12-26. ISO 32000-2 §7.3.10, §12.5.2, §12.7.3, §7.7.4. Extends ADRs 9529 and 10328. Code: `Update::held` and `write_additions` in
`crates/pdf-model/src/view/writing.rs`, `template_widgets.rs` beside it, `Tree::read` in `crates/pdf-model/src/attachment/filing.rs`.
Tests: `crates/viewer-core/tests/fresh_copy.rs`.

## Context

A save adds to what the file already has: an annotation to the page's `/Annots`, a font to the form, a file to the name tree. Each may be stated as a reference, and
the writer rewrote the object the reference names. Where that object is lost, or is something else, the writer defined it, and so gave every other reference to it a
meaning. With the numbers of ADR 10334's context it was also the number of an addition of the same save, and one was written over the other without a word.

## Decision

**A referenced object is rewritten where it holds the kind of value the clause states: an array for `/Annots` and `/Fields`, a dictionary for `/AcroForm`, `/Names`
and `/EmbeddedFiles`.** Otherwise the entry names nothing to add to, and the object that states the entry states the value itself. What the reference named is
left as it is.

**A page read in part is written whole whenever a mark is put on it** (3350-C03). ADR 10328 says the page is written as the entries that could be read. Where
its `/Annots` was a reference to a sound array, only the array was, while the save said that the page had been: the file kept a page that a reader drops at the damage,
its annotations with it.

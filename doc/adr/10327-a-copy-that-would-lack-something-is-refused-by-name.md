# 10327 — A copy that would lack something is refused by name

Status: accepted, 2026-12-26. ISO 32000-2 §7.5.5, §7.7.3.1. Extends ADRs 4219 and 4331. Code: `FreshCopyError::Unreached` in
`crates/pdf-syntax/src/write.rs`, `SaveError::Lacking` and `held_by_a_copy` in `crates/pdf-model/src/view/writing.rs`,
`crates/pdf-transform/src/page_tree.rs`. Tests: `crates/pdf-syntax/tests/fresh_copy.rs`, `crates/viewer-core/tests/fresh_copy.rs`,
`crates/pdf-transform/tests/optimize.rs`.

## Context

A whole copy is the objects its trailer's `/Root` and `/Info` lead to, with the edits put in place of theirs. An edit to an object neither leads to was left
out in silence. ADR 10326 mends the one shape in which that is every page. Others remain: a field only the scan found, a page on a branch the tree lost,
a file attached where the catalog is the program's own.

## Decision

**The writer answers an error that names what the copy would lack**, and writes nothing. It compares the copy with two lists:

- the edits that replace an object the file defines: each has to be in the copy;
- the objects the caller says the copy must hold: every page shown, every annotation added, every file attached.

**The person is told in their words**: the page by its number, the field by its name, the annotation, the file. An object with none of these is named by its number.
The unsaved mark stays on, since nothing was handed to the window.

**A new object nothing refers to is no loss.** An edit may leave a form or a font program behind that a later edit replaced, and an update carries those
too. Where such an object matters, the caller's list has it.

**The optimiser and the redactor refuse the same shape.** Each writes what the catalog leads to, and gave a file with no page for a document that draws some. They
state no tree over the pages: they were asked for the same document smaller or with parts removed, and no reader is asked there. Split takes its pages from the pages
shown, so it holds them all.

## Rejected

- Copying what nothing leads to. The bytes would be in the file and no reader would show them.
- Saying it after the copy is written. The mark would come off for a file without the edit.

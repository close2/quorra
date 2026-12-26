# 10362 — A writer puts a value back where it stands

Status: accepted, 2026-12-26. ISO 32000-2 §7.3.10. Code: `pdf_syntax::place_of`, `Document::place_of` and `Document::value_of` in
`crates/pdf-syntax/src/document/objects.rs`, `Update::place_of` in `crates/pdf-model/src/view/writing.rs`, and every writer that calls them.
Tests: `crates/viewer-core/tests/every_edit_is_saved.rs` (the row `Chained`), `crates/pdf-transform/tests/reference_chains.rs`,
`crates/pdf-syntax/tests/spec_reference_chain.rs`, `crates/pdf-syntax/tests/fresh_copy.rs`.

## Context

An indirect object may itself be only a reference: `8 0 obj 27 0 R endobj`. §7.3.10 lets any value be written as an indirect reference and says "the
semantics are equivalent", so a page whose `/Annots` names object 8 has the annotations object 27 lists. The readers follow such a chain. The writers
took one step, found something that is not an array, and began an empty one. A note added to such a page took every annotation off it, and said nothing.

## Decision

**What is read through a chain is kept through it, and it is written at its end.** `place_of(id, get)` answers two things: the object that holds the value,
and the value. A writer that changes the value writes that object. The objects between are left as they are, and every other name for the value goes on
leading to it.

**One function, for the file and for a set of changes over it.** `Document::place_of` asks the file. A writer with objects of its own gives its own `get`, so
that it reads its last word on each. `Document::value_of(id)` is the value alone, for the many places that only read by number. The bound and the null of a
cycle are the readers' own (`MAX_REFERENCE_DEPTH`).

**`Document::get` keeps its meaning**: the object as the file writes it. It is right in the closures given to `place_of`, and in a walk that copies whole
objects, where a reference crosses as the reference it is.

**The writers of whole files key their sets by place.** A split, a merge, a redaction and a form subset decide what belongs to a page by comparing object
numbers. Two names for one page compare equal only if both are followed to the same object, so page numbers, structure elements and fields are held as places.

**An array named by reference is an array.** `/K` of a structure element may be an indirect array. Two writers took only a direct one, so the
element of a deleted annotation or page stayed in the tree. Both now ask the same way.

## Rejected

- **Making `Document::get` follow the chain.** A copy would then hold the value once for each name, and two names for one object would become two objects.
- **Writing the value at the first name.** The other names would keep the old value, so one page would have two lists of annotations.
- **Straightening chains when a file is opened.** It costs every open something, for a form of file that is rare.

## What is left

The archive conversion rewrites a whole file by its own rules and reads objects by number in many places. It is not covered here.

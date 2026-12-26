# 10398 — What is taken out is known by the object that holds it

Status: accepted, 2026-12-26. ISO 32000-2 §7.3.10, §7.5.6. Finding 3361-C04. Code: `Document::same_object`, `write_rearrangements` and
`unreferenced_in_structure` in `crates/pdf-model/src/view/writing.rs`, `search_owners` in `crates/pdf-model/src/structure/owners.rs`, `slot_of` in
`crates/pdf-model/src/page_tree_edit.rs`, `take_out` in `crates/pdf-transform/src/update.rs`, `crates/pdf-transform/src/update/referrers.rs`.

ADR 10362 has a writer put a value back at the object that holds it. The writers that take something out still compared the numbers two references
state. An annotation a page names by one object and a structure element by another left the page and stayed in the element. A page tree node emptied by a
deletion stayed in its parent's `/Kids`.

**Two references are compared with `Document::same_object`**: the same number, or chains that end at one object. **What goes is marked free with the
object that named it**, so that no reference is left leading to a freed one. A page listed twice, by two objects, is known to be listed twice, and
keeps its object while one listing stays.

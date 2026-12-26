# 10399 — A page is found by any object that leads to it

Status: accepted, 2026-12-26. ISO 32000-2 §7.3.10, §12.3.2.2. Code: `Pages::index_of`, `Pages::indices` and `index_in` in
`crates/pdf-model/src/page.rs`, and the callers that held the map. Tests: `crates/pdf-model/tests/pages_by_another_link.rs`.

## Context

A destination names its page by reference, and the page's number was looked up by the number of that reference in what `/Kids` states. Where `/Kids`
names object 5 and object 5 is `4 0 R`, a destination that names object 4 found no page. The outline, links, beads, document parts, structure
destinations and scripts all ask this way.

## Decision

**`Page::id` stays the object `/Kids` names.** Everything that keys by it goes on agreeing with the tree.

**The lookup accepts every other name.** `Pages::indices` holds a page under the object `/Kids` names and under the one that holds the page. `index_in` asks
the map for the reference as stated and then for the end of its chain. `index_of` compares both on its walk. **Whoever wants each page once** asks `once_each`,
since a page may now be in the map twice.

**A comparison of two pages is `Document::same_object`** (ADR 10398): beads on a page, and the content items of a structure element. The order of
the page's content by the structure tree is kept by the object that holds the page.

`index_of` now answers for a document whose pages were found by scanning, as `indices` always did.

## Cost

A page reached without a chain is found on the first lookup, as before. Building the map asks once more for each page's object, which the walk has just read.

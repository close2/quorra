# 10364 — A page with no place in the tree is offered a copy

Status: accepted, 2026-12-26. ISO 32000-2 §7.7.3, §7.5.6. Extends ADRs 10338 and 10326. Code: `SaveError::Unplaced` in `crates/pdf-model/src/view.rs`,
`ViewState::write_edits` in `crates/pdf-model/src/view/writing.rs`. Test: `a_page_added_to_a_file_with_no_page_tree_is_saved_in_a_copy` in
`crates/viewer-core/tests/every_edit_is_saved.rs`.

## Context

Some files have pages and no page tree that leads to them. This program finds the pages by a search and shows them. A page brought in by form data can be
added to such a document. An update has no node to put it under. The guard of ADR 10338 then refused the save, because the marks on that page
were nowhere, and offered nothing. The person could not save at all.

A whole copy states a tree of its own over the pages found, the added one among them, and loses nothing.

## Decision

**The refusal has its own name, and offers the copy.** `SaveError::Unplaced` says how many pages have no place, and `offers_fresh_copy` is true of it, so a host
asks what it asks for a rebuilt table. It is told before the guard runs, whether or not anything was put on the page, because the page itself is
what would be missing.

**The guard's own refusal still offers nothing.** Where a writer lost a mark for a reason nobody knows, a copy is made of the same objects and would lack it
too.

## Rejected

Building a page tree in the update. It would write every page's `/Parent` again, which is a rewrite of the producer's objects in a form of save that
promises to add only.

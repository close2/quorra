# 8165 — Every reader of a page's annotations reads the page as shown, and a deleted annotation leaves the structure tree

Session 2995. Status: **accepted and built** in `crates/pdf-model/src/view/markup.rs` (`ViewState::shown_on`),
`tab_order.rs` (`order`), `view/annotations.rs` (`link_at`), `retrieval.rs` (`shown_annotations`),
`structure.rs` (`shown_annotation_rectangles`), `view/writing.rs` (`unreferenced_in_structure`) and
`viewer-core`'s `viewer/accessibility.rs`. Context: ADRs 8125, 8126 (delete and move), 7990 (`seen_on`).
Clauses: ISO 32000-2 §12.5.1, §12.5.5, Table 176, §14.7.5.3 (Table 358), §14.7.5.4, Table 355, §7.3.10.

## The decision

1. **One view of a page's annotations.** `ViewState::shown_on` is the page's `/Annots` through `as_shown` — a
   deleted annotation dropped, a moved or resized one placed — then what this session added, in §12.5.5's
   painting order; `seen_on` is the same without the entries written inline. Drawing, hit-testing and popups
   already read it (ADR 8126). Now so do:
   - **tab order**: `tab_order::order` takes the `ViewState`; §12.5.1's `R`, `C` and `W` sort the shown
     rectangles, and a deleted annotation is not visited;
   - **links**: `view::link_at` walks the shown entries, so a deleted link is followed nowhere and a moved
     one is pressed where it is; `link::links` stays the file's own answer, for a caller with no session;
   - **retrieval**: `retrieval::shown_annotations` beside `annotations`, the second kept for a caller that
     holds a file and no session (`pdf-transform`, filing), so `text_under` reads what a moved highlight covers;
   - **§14.7.5.3's object references** in the accessibility tree: an element is placed by
     `structure::shown_annotation_rectangles`, and a deleted annotation is withheld as an object §8.11 hid
     (`withhold_hidden`), so an element whose only content it was is not offered.
2. **What the structure tree says after a deletion.** Table 358 makes `/Obj` "(Required; shall be an indirect
   reference)", and §7.3.10 reads a reference to a free object as `null`, so an object reference left naming
   the freed annotation would be one without its required object. The save takes the reference out of the
   element that holds it, in the same update: the element is the one §14.7.5.4's parent tree names under the
   annotation's `/StructParent` ("an indirect reference to the parent structure element"). The element keeps
   every other content item; one left with none states no `/K`, which Table 355 makes optional, and stays in
   the tree (its `/T`, `/Alt` or `/ID` may be what something else names). A reference written as an object of
   its own is freed with the annotation. The parent tree's entry under the key stays: it names an element
   that still exists, and §14.7.5.4 asks an entry for every object that is a content item, not that every
   entry have one.

## What it costs

An annotation whose `/StructParent` is absent, or whose key leads to an element that does not name it, breaks
Table 166's `/StructParent`, "Required if the annotation is a structural content item"; its reference is not searched for across
the whole tree, and stays as the producer wrote it. Ten lines of a bounded walk would find it; the parent tree
is the route the clause states, and the corpus would say whether the walk is owed.

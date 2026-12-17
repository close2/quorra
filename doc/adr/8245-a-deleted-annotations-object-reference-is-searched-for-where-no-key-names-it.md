# 8245 — A deleted annotation's object reference is searched for where no key names its element

Session 3005. Status: **accepted and built** in `crates/pdf-model/src/structure/owners.rs`
(`Tree::reference_holders`), `structure.rs` (`OwnerSearch::passed_over`), `view/writing.rs`
(`unreferenced_in_structure`), `view.rs` (`Written::structure_unsearched`) and `viewer-core`'s
`viewer/editing.rs`. Context: ADR 8165 (its cost), ADR 1151 (the widget search). Clauses: ISO 32000-2
§14.7.5.3 (Table 358), §14.7.5.4 (Table 359), §14.7.2 (Table 355), §7.3.10, §7.5.6.

## The decision

1. **The element's own `/K` is the route where the key fails.** ADR 8165 finds the element holding a
   deleted annotation's object reference through the annotation's `/StructParent` and §14.7.5.4's parent
   tree. Where the annotation states no key, or its key leads to an element whose `/K` does not name it,
   the file has broken Table 359's "Required for all objects that are structural content items" — if any
   element names it at all — and the half still standing is §14.7.5.3's: "the object shall be identified
   in the structure element's K entry by an object reference dictionary". So the save searches the tree
   from the root for every element whose `/K` names one of those annotations, and takes the reference out
   of each as ADR 8165 does: other content items kept, an element left empty stating no `/K`, a reference
   written as an object of its own freed. Every element holding a reference to any deleted annotation is
   written once, whichever route found it.
2. **Bounded, because the tree is the file's.** The search is the one ADR 1151 built for a widget without
   its key, now `Tree::reference_holders` with the budget the caller's: each element entered once by its
   number (a `/K` naming an ancestor terminates), no deeper than `MAX_DEPTH`, and at most `MAX_ELEMENTS`
   entered — the bound `Tree::walk` keeps over a whole tree, eight times ISO 32000-2's own 129 389 items.
   A page turn keeps `MAX_OBJECT_SEARCH`; a save runs once and is allowed the whole tree.
3. **Said out loud where it stopped short.** An element written inline in its parent's `/K` has no number
   to be written again under, and is passed over; a search that passed one over or spent its budget
   answers the annotations it looked for in `Written::structure_unsearched`, and viewer-core reports each
   as an annotation the tree may still name.

## What it costs

A reference held by an inline element is not taken out: writing it would mean writing its nearest
numbered ancestor again with the nested edit, and no corpus document is known to need it. The parent
tree's entries are not rewritten, as ADR 8165 says.

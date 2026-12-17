# 8325 — A reference held by an inline element is taken out by writing the object that holds it

Session 3015. Status: **accepted and built** in `crates/pdf-model/src/structure/owners.rs`
(`Tree::reference_holders`' `inline`, `OwnerSearch::inline_anchors`) and `view/writing.rs`
(`without_references`). Context: ADRs 8165 and 8245 (what this finishes). Clauses: ISO 32000-2
§14.7.5.3 (Table 358), §14.7.2 (Tables 354 and 355), §7.3.10, §7.5.6.

## The decision

1. **An inline element is part of its holder's bytes.** Table 355 lets `/K` hold a structure element
   dictionary directly, and §7.3.10 makes such a dictionary a direct object: it has no number to be
   written again under, but the nearest object that has one — the element above it, or the root —
   holds it whole. So a save that deletes an annotation searches inline elements too, and where an
   object reference to the annotation is below one, the search answers that nearest numbered object.
2. **That object is written again in the same §7.5.6 update** with the reference gone, at whatever
   depth of inline nesting it was: every other entry and content item as the producer wrote it, the
   inline element kept in its place, and stating no `/K` once its only content item is gone, as
   ADR 8165 has a numbered element do (Table 355 makes `/K` optional). Where the root is written
   inline in the catalog, the catalog is the object written.
3. **The report is kept for the budget alone.** `Written::structure_unsearched` names the annotation
   only where the search spent `MAX_ELEMENTS`; an inline element is no longer a reason. The
   page-turn search for widgets (ADR 1151) still passes inline elements over, because a walk pruned
   to identities could not enter one.

## What it costs

A save writes a larger object where the reference was nested: the whole section, not one element.
That is the cost of the producer's choice to write the element inline, and it is paid only on a
save that deletes such an annotation.

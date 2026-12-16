# 8125 — A reader deletes an annotation, and Table 167's `Locked` is the reader's to set

Session 2990. Status: **accepted and built** in `crates/pdf-model/src/view/comments.rs`
(`ViewState::remove_annotation`, `removal`, `RearrangeRefusal`), `view/writing.rs`
(`write_rearrangements`), `restriction.rs` (`Restriction::AnnotationPropertiesLocked`, `locked_in_place`) and
`viewer-core`'s `Edit::Delete`. Context: ADR 7991 (`doc/todo/33` §4, the plan), ADR 8069 (verbs 1 to 3),
ADR 1180 (bit 8 "executed by there being nothing to allow"), ADR 4007 (the read-only flags' shape).
Clauses: ISO 32000-2 §7.5.4, §7.5.6, §12.5.3 (Table 167), §12.5.6.2 (Table 172), §12.5.6.14 (Table 186).

## The decision

1. **Bit 8 is a restriction of its own.** `Restriction::AnnotationPropertiesLocked`, worded in
   `viewer_core::notes::restricted` and `pdf_transform`'s list. It is asserted by `restriction::locked_in_place`
   — not by `asserted`, whose annotation is the one whose *contents* change and is asked bit 10 — for every
   annotation a deletion takes or a move translates, read through an import's `/F` change. `viewer-core` puts it
   beside `asserted(Annotate, None, None)` under the one level the reader set for `Operation::Annotate`, so
   `off`, `on`, ask and warn all apply and nothing refuses at the call (CLAUDE.md, *A document's restrictions
   are the reader's to set*). Annotating already covers the edit: Table 22's bit 6 is "\[a]dd or modify text
   annotations" and Table 257's level 3 names "annotation creation, deletion, and modification", so no new
   operation and no new level. The two rows each say what the other does not restrict, and the code follows:
   bit 10 is not asked of a deletion or a move, nor bit 8 of a contents edit. The confined protocol needs no
   byte for it: a restriction crosses worded, as every other does.
2. **A deletion takes the thread.** The annotation, the popup that is its window (Table 172 `/Popup`, Table
   186 `/Parent`), and every annotation on its page whose `/IRT` reaches it, transitively — each would
   otherwise name a deleted object. A popup alone and a widget are refused (`RearrangeRefusal::Popup`,
   `Widget`): one is its parent's window, the other its field's, and neither is this verb's to remove. One that
   files a file attached this session is refused too: detaching takes both.
3. **The write-back** is §7.5.6's update: the page's `/Annots` written again without them, where the array is
   (inline in the page or its own object), and each object the file states marked free through
   `pdf_syntax::write::incremental_update_freeing` (§7.5.4), the producer's bytes left in the earlier
   revision. An annotation this session added is dropped from the log's additions and never written. A
   structure tree's `/OBJR` naming a deleted annotation then names a free object, which §7.3.10 reads as null.
4. **The log** holds `Done::Delete { annotation }`; undo is the replay, so `clear_all_rearrangements` is the
   fourth clear it starts from. Table 258's `Delete` is reported to the usage-rights check.

## What is left

The page's tab order, links and text retrieval read `/Annots` without the view state, so a deleted annotation
still reaches them until the save; no host offers the gesture yet.

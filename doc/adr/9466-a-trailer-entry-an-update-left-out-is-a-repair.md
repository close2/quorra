# 9466 — A trailer entry an update left out is a repair, and a section's own keys stay its own

Status: accepted. Session 3158. Answers review 2326's F10. Clauses: ISO 32000-2 §7.5.6, §7.5.8.4,
Table 17, Annex F.

## Context

§7.5.6: "The added trailer shall contain all the entries except the Prev entry (if present) from the
previous trailer, whether modified or not." Where a newer trailer left an entry out, `merge_trailer`
filled it in from an older one silently. The forward walk behind `Document::version` and
`each_revision` laid a hybrid file's `/XRefStm` stream dictionary over the table's trailer, so `/Type
/XRef`, `/W`, `/Index`, `/Length` and `/Filter` became the revision's trailer entries, and an older
stream revision's `/W` or `/Prev` stayed in every later revision's trailer.

## Decision

- Reading the chain newest first, an older trailer that supplies an entry no newer one stated records
  `TRAILER_ENTRY_INHERITED` (§7.5.6) at the older section's offset; the entry is still taken, which is
  the recovery. The keys that describe a section rather than the file — `/Prev`, `/XRefStm`, and a
  cross-reference stream's own `/Type`, `/W`, `/Index`, `/Length`, `/Filter`, `/DecodeParms`, `/F`,
  `/FFilter`, `/FDecodeParms`, `/DL` (`SECTION_OWN_KEYS`) — are never an update's to restate.
- The forward walk lays a hybrid stream's entries and not its dictionary, and takes the section-own
  keys off the accumulated trailer before laying each section's, so a revision's trailer is the
  entries it inherited under its own.

Annex F's main trailer "should not contain any entries other than Size", so a linearized file
inherits nothing and logs nothing.

Tests: `reader_review_2326.rs::a_trailer_entry_an_update_left_out_is_a_repair` and
`::a_hybrid_streams_own_keys_are_not_its_revisions_trailer`.

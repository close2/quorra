# 8501 — An incomplete history entry is removed where a profile discards metadata

Session 3037. Status: **accepted**. Row: `metadata/provenance-recorded-action-fields-four`
(ISO 19005-4 section 6.7.5). Context: ADR 7471 (the removal owed), `doc/questions/A48`, ADR 8469's
test, RFC 0007.

## Context

ADR 7471 found the owed answer: an `xmpMM:History` entry stating no `action` or no `when` is
removed, never completed, since completing it writes a provenance nobody has (A48). It named the
build and left the row `NotBuiltYet`. Re-ranked after rounds 3031 to 3035, the row is one of the
veraPDF groups at four document × levels (`6-7-5-t01-pass-b` and `-c`, part 4, both shipped
profiles), and the only one of the top groups whose remedy the file states whole: the entry to
remove is the one the row faults, and the packet holds everything else.

## Decision

- `pdf_archive::incomplete_history_entries` reports the entries the row faults, by position, from
  the same reading the row uses (`action_faults`), so the cut and the judgement cannot drift apart.
- `prepare/history_entries.rs` removes them with `pdf_model::xmp::remove_items`, reads the packet
  back and refuses if any entry is left that the row would still fault. It is the newest writer of
  `Edited`'s chain, and the conversion's own `converted` entry names each removed entry's fields.
- The row answers `Loses(MetadataProperty, HistoryEntryRemoved)`. `as-if-printed` and `as-shown`
  now `discard` at the site: each profile's yardstick is what a page prints or shows, and neither
  shows an XMP history. `only-metadata-loss` and `keep-everything` keep their argued `stop`.
- `pdf_model::xmp`'s editor asks whether a cut names an items property before it asks for
  `xmpMM:History`'s own landmark. In the other order a cut naming the history removed nothing and
  said nothing, which is how the bug was found.

## Consequences

- Both witnesses convert under both shipped profiles and pass veraPDF at part 4; `-pass-a`, whose
  history is complete, is unchanged.
- `Rewrite::HistoryEntryRemoved` (`history-entry-removed`) is counted and reported like every packet
  rewrite. `HISTORY_ENTRY_NOT_CUT_YET` is gone, and the row leaves `REFUSED_BY_NAME`.

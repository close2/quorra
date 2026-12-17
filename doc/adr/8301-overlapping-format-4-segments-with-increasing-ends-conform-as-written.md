# 8301 — Overlapping format 4 segments whose `endCode`s increase conform as written

Session 3012. Status: **accepted, built** (a test, no change to the judge). Context: ADRs 5109,
8157, 8158, 8205. Clauses: ISO 32000-2 §9.9 (Table 124); ISO 19005-2 section 6.2.11.2; ISO
19005-4 section 6.2.10.2. The OpenType specification 1.9.1's `cmap` page and the TrueType Reference
Manual's chapter 6 `cmap` page, both read online on 2026-12-17 (`doc/third-party-data.md`).

## The question

ADR 8205 restates, for drawing and the archive, a format 4 subtable whose segments share an
`endCode`, which the judge names `CmapFault::Order(4)`. Segments that overlap while their `endCode`s
strictly increase are not named, so the archive copies such a program unchanged and drawing reads it
by the text's search. Is that overlap a departure the judge should name?

## What the texts say

- **The font specifications.** Both pages state the order and nothing else about the segments'
  ranges: OpenType's "The segments are sorted in order of increasing endCode values", the Manual's
  the same sentence. Neither states that format 4's segments may not overlap. OpenType states it
  for format 12's groups ("A group's endCharCode must be less than the startCharCode of the
  following group, if any"), so its silence for format 4 is not an oversight the reader may fill.
- **The search.** Both pages define the lookup: the first `endCode` greater than or equal to the
  code; where that segment's `startCode` is after the code, the missing glyph. One answer for every
  code, overlap or not: a code a later segment holds before an earlier segment's start is the
  missing glyph (`overlapping_format_4_segments_with_increasing_ends_conform`).
- **PDF/A.** ISO 19005-2 section 6.2.11.2 holds every font program "to the font specifications
  referenced by these provisions", and its NOTE leaves "the manner in which font conformance is
  determined" open; ISO 19005-4 section 6.2.10.2 is the same rule over ISO 32000-2. The intent
  stated above section 6.2.11.2 — future rendering that "matches, on a glyph by glyph basis, the
  static appearance of the file as originally created" — is met by a program whose every code the
  specification maps one way. veraPDF reads no `cmap` segment (`doc/veraPDF-library` holds no
  `endCode`), which is no evidence either way.

## Decision

**Conforming as written.** The judge names no departure for overlap with strictly increasing
`endCode`s, and the archive copies the program unchanged, the producer's bytes kept. A reader that
binary-searches for a segment holding the code (`read-fonts`, ADR 8157) departs from the text; that
is a reader's defect, answered for drawing by ADR 8205's loader repair, which cuts the later segment
to the codes past the earlier one's end (`a_segment_holding_an_earlier_one_is_cut_to_the_codes_past_it`).
Rewriting a conforming program to suit a reader would be matching another implementation rather
than the specification (CLAUDE.md principle 5).

What would reopen it: a published OpenType or ISO/IEC 14496-22 text, or an erratum, that forbids
overlap in format 4.

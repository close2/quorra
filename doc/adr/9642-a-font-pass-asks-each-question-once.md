# 9642 — A font pass asks each question once

Status: accepted. Session 3193. Review 3167 findings F16 and F18. Clauses: ISO 32000-2 §9.7.6.2, §9.7.6.3. Builds
on ADR 2162.

## Context

The font passes were products of the file's counts. A face was asked for a glyph and an advance at every occurrence of a
code, up to the 4 MiB of strings the survey keeps. The proof after glyphs are given decoded the program's whole `loca`
for each glyph it compared. A font named by a finding was looked up by reading every font of the survey, and a
`CIDFont`'s other users by reading every font the `.notdef` rows name.

## Decision

- `distinct_codes` gives the codes a font's strings hold, once each. Two codes are one where their value, their length and
  whether they matched a codespace range agree: §9.7.6.3 draws an unmatched code otherwise. Every loop that asked per
  occurrence takes it, except the four proofs of `cid_notdef_glyph` and `cid_cff_notdef_glyph` that compare a string's
  decoding before and after, whose subject is the string.
- `Outlines` holds a program's decoded `loca` for as many glyphs as are asked.
- `ShownByObject` indexes the survey by font object, and the fonts of the `.notdef` rows are grouped by their `CIDFont`,
  once for a pass.

Each is proved by counting the work rather than by a clock: the counters are compiled into the tests only.

Tests: `fonts::a_face_is_asked_once_for_each_code_however_often_it_is_shown`,
`truetype_cmap::the_proof_of_the_given_glyphs_decodes_the_loca_once`,
`fonts_given_a_glyph_are_grouped_by_descendant_in_one_pass`.

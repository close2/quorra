# 7231 — A CID past 65535 has no charset entry, and the refusal says so

Session 2878. Status: **accepted** and built. Narrows the sentence of ADR 2598 (a CID a CID-keyed
CFF charset lacks is added to it). Clauses: ISO 32000-2 §9.7.4.2, §9.7.6.3; Adobe Technical Note
#5176 section 13; ISO 19005-2 sections 6.2.11.8 and 6.1.13 (paraphrased, ADR 0187). Code:
`crates/pdf-archive-convert/src/fonts/cid_cff_notdef_glyph.rs` (`CID_PAST_THE_CHARSET`,
`shows_a_cid_past_the_charset`), `src/fonts/truetype_cmap.rs` (`cid_cff_given`). Test:
`tests/archive/cid_cff_notdef_glyph.rs`'s
`a_cid_past_65535_is_refused_naming_the_charset_that_cannot_hold_it`.

## Context

`6-1-13-t10-fail-a` shows `<3f00>`, which its embedded CMap sends to CID 65536 in a `CIDFontType0`.
The charset holds no such CID, so §9.7.6.3 draws CID 0. ADR 2598 adds the missing CID to the
charset, but a charset states each CID as a 16-bit number (`pdf_font::cff::CidToGive::cid` is a
`u16`), so this copy cannot be made. The refusal listed the route's conditions as if one of them had
merely failed.

## Decision

1. **The refusal names the reason**: no charset can key a glyph by a CID past 65535. The only route
   left is to send the code to another CID by restating the font's encoding, and this conversion
   restates only `Identity-H` (ADR 2622) and an invalid code's own CMap (ADR 3237).
2. **Nothing is built.** At part 2 the file is also refused by `implementation-limits/character-identifiers`
   (section 6.1.13 at `not-this-target`), so a remedy for the `.notdef` rows alone would convert
   nothing there. At part 4 such a remedy would restate a valid code's mapping in an embedded
   CMap. That is a new construction, and it should be argued when a part 4 witness exists.

## Consequences

The witness stays refused at 2b under both profiles, with a sentence that is true of it.

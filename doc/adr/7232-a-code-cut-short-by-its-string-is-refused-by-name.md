# 7232 — A code cut short by its string is refused by name

Session 2878. Status: **accepted** and built; the construction is asked in `doc/questions/Q2379`.
Context: ADR 3237 (an invalid code given a codespace range of exactly its bytes), ADR 2622 (the
restated `Identity-H`). Clauses: ISO 32000-2 §9.7.6.3; ISO 19005-2 section 6.2.11.8, ISO 19005-4
section 6.2.10.9 (paraphrased, ADR 0187). Code: `crates/pdf-archive-convert/src/fonts/cid_notdef_glyph.rs`
(`CODE_CUT_SHORT`, `ends_inside_a_code`), `src/fonts/truetype_cmap.rs`. Test:
`tests/archive/cid_notdef_glyph.rs`'s `a_string_ending_partway_through_a_code_is_refused_saying_so`.

## Context

`6-2-11-4-1-t02-fail-e` and `6-2-10-4-1-t02-fail-e` show `(#)` under `Identity-H`. §9.7.6.3 takes
the two-byte range that `#` begins, and the string has no second byte, so the one-byte code is
invalid and drawn as CID 0. The refusal was ADR 2557's CID 0 sentence, which describes a code whose
own CID is 0. This code has no CID.

## Decision

1. **A string's last code is cut short** where it is invalid and the same string with one more
   byte would have made that code longer. This is §9.7.6.3's own test ("the length of the codes in
   the chosen codespace range determines the total number of bytes to consume"), asked of the
   reader rather than computed again here.
2. **The refusal says why ADR 3237 does not reach it.** A range of exactly the code's bytes is
   shorter than every range its first byte begins, so adding it would change how every other code
   beginning with that byte is read.
3. **The construction that would reach it is a question**, Q2379: restate the encoding with the
   range split around the byte. It invents no mark, but it changes how codes no page shows are
   read.

## Consequences

Both witnesses stay refused, with a sentence that is true of them, until Q2379 is answered.

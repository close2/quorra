# 10220 — A map written again defines no code the clause leaves undefined, and no private value a requirement waits for

> **Amended by ADR 10278**: a split range keeps the producer's last code, and is not cut at the bound.
> **Amended by ADR 10626**: a code past a range's last byte is given the character counted on to, under `counted-character`.

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.10.3, ISO 19005-2 sections 6.2.11.7.2 and 6.2.11.7.3; ADRs 2294, 8799, 10001;
review 3330, findings C03 and C04. Code: `crates/pdf-archive-convert/src/to_unicode.rs`, `to_unicode/placeholders.rs`,
`to_unicode/unknown.rs`. Tests: `tests/archive.rs`, `to_unicode/placeholders.rs`.

## Decision

1. **A range split around a placeholder stops where the clause stops.** The second half of a split range starts at a later code with a later
   destination, so its last byte reached 255 at a later code than the producer's did, and codes the producer's range left undefined were
   given a value. The split is cut at the producer's own bound, and the proof beside it refuses a map that answers for a code the source
   did not. A code this leaves without a character is counted as any other is.
2. **At Level A a private-use value is written only where no requirement waits for it.** Section 6.2.11.7.3 asks an `/ActualText` of every
   character mapped to the Unicode Private Use Area. A glyph name can spell such a value (`uniE000`). Where a showing of the code lies under
   no replacement, writing it traded one failure for another. The code is then one no character was found for. Where each showing has its
   replacement the value is written, as at the other levels.

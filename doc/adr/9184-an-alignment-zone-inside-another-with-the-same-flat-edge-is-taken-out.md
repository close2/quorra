# 9184 — An alignment zone inside another of its side with the same flat edge is taken out

Status: accepted and built. Session 3123. Amends ADR 8023's row for `issue1905`. Built in
`crates/pdf-font/src/type1_followed.rs` (`zones_too_close`, `with_nested_zones_removed`). Clauses: ISO 19005-2
section 6.2.11.2, ISO 19005-4 section 6.2.10.2, ISO 32000-2 §9.9, Adobe Type 1 Font Format (1990) sections 5.3 to
5.5 and 5.8, cited and paraphrased.

## Context

Sections 5.3, 5.4 and 5.8 keep a font's alignment zones 2 × `BlueFuzz` + 1 units apart. Three programs of
`issue1905.pdf` state `/BlueValues [0 0]` and `/OtherBlues [-216 0]`: 0 units apart where 3 are asked. ADR 8023 refused
it because the zones' edges are the producer's values.

## Decision

**A zone lying inside another zone of its side whose flat edge is the same is taken out of its array.** Section 5.3
makes `BlueValues`' first pair the baseline's bottom zone and the rest top zones; section 5.4 makes `OtherBlues`
bottom zones. A bottom zone aligns a feature's bottom to its top value, a top zone a feature's top to its bottom
value. A zone inside another with that same edge aligns no feature anywhere but where the outer zone aligns it: no
edge the producer stated moves, and none is chosen. Of two equal zones the later goes; `BlueValues`' baseline pair
goes only as the array's one pair, since section 5.3 puts it first. A font stating `FamilyBlues` or
`FamilyOtherBlues` keeps its zones and its departure: section 5.5 compares the font's zones with the family's.

Zones closer than allowed where neither is redundant stay refused by name.

## Consequences

`issue1905`'s two programs keep `/OtherBlues [-216 0]` alone, whose 216 units then take ADR 8805's `BlueScale`
restatement at `content-as-drawn`; no loss is named for the zone itself.

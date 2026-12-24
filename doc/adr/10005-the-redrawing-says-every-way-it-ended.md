# 10005 — The redrawing says every way it ended

Status: accepted, 2026-12-24; built in `crates/pdf-archive-convert/src/redrawn.rs` (`proved`,
`Redrawing::ended`) and `report.rs`.
Context: ADR 9901, "Bounds"; review 3277, finding C05.

## The question

ADR 9901 says the report names the bound that ended a redrawing. Four ends said nothing: no second
file could be written, a font failed its proof, the 18 conversions ran out, or the redrawn document
converted to no better an answer. One font that failed its proof also took every other font of the
document with it.

## Decision

1. Each font is proved once, against a second file holding all of them, before any conversion is
   tried. One that fails is named as not redrawn, and the others go on. What the proof reads of a
   font is the objects written for it, which are the same in every later file.
2. Where no second file can be written, every font is named with that reason.
3. The other ends are one sentence in the report and in its JSON (`ended`). The bound on conversions
   is said even where the document converts, because a font may then be redrawn that could have kept
   its own program.

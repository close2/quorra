# 11439 — A box on a ruled line covers nothing

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §12.7.5.5. Changes [11399](11399-a-box-covers-what-looks-another-way-because-of-it.md) in the first point of what it does not say.
Code: `Compared::is_on_a_rule` in `crates/pdf-difference/src/dots.rs`.

## Context

Forms print a line to sign on. Whoever signs there crosses it, and by ADR 11399 the signature *covers something that was signed*, which is loud (ADR 11105). So nearly every honest second signature on paper-like
forms would be a warning, and who is warned of nothing three times does not read the fourth.

## Decision

**Ink of a ruled line is not counted as covered**: ink an inch long at the least and two points thick at the most, level or upright, as the earlier page shows it. The rule of a table is one too. No letter and no
figure has a stroke of that shape, and a word that stands on the line is thicker there, so a box over it is still told.

**What this gives away**: a box that hides a ruled line and nothing else is *told* or *quiet*, not loud. The place itself is marked as before, and what the page says did not change with it. A line struck through
a word, to void it, is on the word's ink and counts.

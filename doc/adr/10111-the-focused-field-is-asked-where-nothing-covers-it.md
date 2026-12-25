# 10111 — The focused field is asked where nothing covers it

Status: accepted. Session 3301. Review 3298's C05. Clauses: ISO 32000-2 §12.5.1, §12.5.2.
Amends ADR 10050.
Code: `crates/viewer-ui/src/bin/quorra/typing/aiming.rs` (`place_on`, `cells`), `typing/choices.rs`.

## Context

`quorra` asks the core about the field being typed in by a point of it, and after a Tab took the middle. Where another field is drawn over the
middle, the point names that field, and the characters went into it while the ring was round the one beneath.

## Decision

**The point is one that answers for the focused widget**: its middle, or else the nearest place where it is the one on top. The edges of the
other widgets cut the field into cells, and one widget is on top in the whole of a cell, so one point of each is enough. A widget beneath the field
covers none of it: each cell is asked, not judged by what shares it. The 256 nearest are asked, because a file can cut a field into millions. The
value, the caret and the
offset are all asked by that point, so they agree.

A field with no such place takes no typing in this window, and the window says so. An annotation of no field that lies under one, such as a link,
takes no characters and is not spoken of. Nobody could see what they
typed there.

## What shows it

`window/headless/typing_and_its_field.rs` in `viewer-ui`.

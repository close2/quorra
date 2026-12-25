# 10112 — A raster excuses only the characters it holds

Status: accepted. Session 3301. Review 3298's C10. Clause: ISO 32000-2 §12.7.4.3.
Amends ADR 10056.
Code: `crates/print-windows/src/job/steps.rs` (`text_lost`, `stands_in_a_raster`).

## Context

The check of a printed form reads each field's text back from the package. Text drawn inside a raster region is not in it, and ADR 10056
excused a field whose box met such a region. A region over one corner of a field therefore excused the loss of all of its characters.

## Decision

**Each character is asked by its own outline.** A field is excused only where some of its glyphs meet a raster, and where the text read back
holds every glyph that does not, in order. Where the page's glyphs do not name all of the field's characters, there is nothing finer to ask
than the field's box, and the old rule stands.

## What shows it

`a_raster_excuses_the_characters_it_holds_and_no_others` in `crates/print-windows/src/job/steps.rs`.

# 7821 — Text a soft mask shows is not text of the page

Session 2952, an audit round (review 2368, finding X02). Status: **accepted and built**
(`ReadingMark`, `Interpreter::reading_mark` and `Interpreter::rewind_reading` in
`crates/pdf-model/src/content/transparency/group_runs.rs`; the wind-back around the mask group's
run in `soft_mask.rs`'s `build_soft_mask`; the test
`content::text::tests::text_inside_a_soft_mask_group_is_not_read_back`). ADR 2080.

## The question

A soft mask's group was run with the page's readback open. A luminosity mask made of a word — a
fade, a knocked-out title — read that word back into the page's text, its layer and its marked
content, so a person could select, copy and find characters the page never paints as text.

## The reading

ISO 32000-2 §11.6.5.1: "The mask values shall be derived from those of a transparency group, using
one of the two methods described in 11.5.2 … and 11.5.3". The group gives mask values and nothing
else; it is not an element of the page and nothing it shows is the page's text. §9.10.1's
extraction is of the text a page shows.

## The decision

The reader's accumulators — the text, its layer, the word gaps, the marked-content, `/Alt`,
artifact and associated-file spans, the inferred-separator and unnamed-code counts, the
`ReversedChars` depth and the text cursor — are recorded before the group's first run and put back
once both its runs are drawn. ADR 2080's mark is split in two so that the second run's rewind and
this one share one list of what a reader gets.

**The picture's counters are not wound back.** A mask's glyph decides pixels through the mask, so
`glyphs`, the missing- and blank-glyph counts, the vertical-form count, the glyph coverage and the
count of show operations stay as the run left them; they measure what was drawn, and a glyph a mask
lost is a lost mark like any other.

## What it leaves

A redaction walks a mask's group beside the interpreter (ADR 1352) and holds the two to one count of
codes, so it states `ViewState::count_mask_text` and the group's codes stay in its layer; no other
host does, and none can have it from a document.

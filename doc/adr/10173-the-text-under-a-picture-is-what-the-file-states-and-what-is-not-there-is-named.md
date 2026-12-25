# 10173 — The text under a picture is what the file states, and what is not there is named

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.10.2; ISO 19005-2 section 6.2.11.7.2; ADRs 10001, 10020, 10021, 10098 and
10172. Code: `crates/pdf-model/src/content/ledger.rs` (`stated_text`, `ShownFont`), `content/text/show.rs`;
`crates/pdf-archive-convert/src/fonts/photographed.rs`, `photographed/pieces.rs`, `photographed/text_layer.rs`,
`statement/fonts.rs`, `report.rs`. Tests: `tests/archive/the_picture_is_always_had.rs`.

## The question

A page kept as its picture has its text laid invisibly under it, as the window reads it. The window takes the first value the
file gives a code, a placeholder too (ADR 10098). So U+0000 lay under a picture where the file's own encoding names the letter,
though a page that keeps its fonts gets that letter.

The report named the count of the codes without a character and not their fonts. It said that they were left out where U+FFFD
had been laid for them. And of a page whose strings were never read it said that the page shows no text.

## Decision

**What is laid is `stated_text`, the answer a kept font's map is written from.** The ledger of the content keeps it beside the
window's text, for those entries alone where the two differ. A replacement text stands as it did, for it speaks of the place and
not of the code.

**The report says of each such page**

- how many codes name no character, in which fonts, by `/BaseFont`, or by resource name where a font states none;
- whether they are in the picture only or lie under it as U+FFFD;
- that the page shows text whose codes were not read, where it does. Then it is not said that the page shows no text.

The page of statements in the archive says the same three things, with the counts and without the fonts.

## What it costs

The ledger holds a font's object and name for the entries that are assumed, one record shared by a string's. A window keeps no ledger.

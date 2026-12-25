# 10099 — A `/ToUnicode` based on another is read with it everywhere

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.10.3 and Table 118 (`/UseCMap`); ISO 19005-2 section 6.2.11.7.2.
Code: `crates/pdf-font/src/tounicode.rs`, `stated.rs`; `crates/pdf-archive/src/table/fonts.rs`;
`crates/pdf-archive-convert/src/to_unicode.rs`, `fonts/rekeyed.rs`, `preserve.rs`.

## The question

Table 118 lets a map name another in `/UseCMap` and hold only what differs. The window read both. The checker's rows, the
search for forbidden values and four places of the converter read the first alone. A code the base maps was called unmapped,
and U+0000 in the base was not found.

## Decision

**`pdf_font::to_unicode` is the one way to read a font's map**, under a Type 3 font as under any other, and it follows
`/UseCMap`. A value of the base counts only where the map on top does not replace it.

**The base may serve another font, so it is not rewritten. Where it matters, the converter writes the two as one map**:

- the base holds a placeholder that the map on top does not replace;
- the map on top gives a placeholder for a code the base maps. The placeholder replaced the base's character (Table 118), so the
  character is not the file's statement of that code. Taking the placeholder out and leaving the base would bring it back;
- a published base gives a placeholder for a code the page shows.

In the one map, a value of the base stands only where it is what the two together answer.

**A base that is one of Adobe's published maps, named and not held, is asked about the shown codes only.** `Adobe-KR-UCS2` states
U+0000 for some of its CIDs. The file does not hold that table, so no fault is found in the table itself. But a shown code that
reads as U+0000 through it is mapped to no usable value, whoever wrote the table, and the checker says so on the row that asks
for a value of each shown code. The converter writes what else the file states, or that the character is unknown.

**A base past the depth of the chain stays the new map's base** (ADR 10174).

**The one map can fail to be written**, past the budget of its proof. A font whose strings are not known then keeps its base, with
the base's character standing: a wrong character for a code nobody is known to show is the smaller harm than no file.

# 10020 — A page lacks a character only where a code it shows has none

Status: accepted, 2026-12-24. Context: ISO 19005-2 section 6.2.11.7.2; ISO 32000-2 §8.11.3.2 and §14.9.4; review 3290,
findings C05 and C06. Amends ADR 9981. Code: `crates/pdf-model/src/content/ledger.rs`, `content/text/show.rs`,
`crates/pdf-archive-convert/src/fonts/photographed.rs`. Tests: `tests/archive/the_picture_is_always_had.rs`.

At Level U a page may be kept as its picture where every code it shows has a character to lie under it. Two counts stood in for
that, and both said no too often.

- **C05.** A code in a layer that is off, or in a span whose `/ActualText` replaces it, was counted as lacking a character. The
  first is not shown, and the second has its text: §14.9.4 puts the replacement in its place. Neither is counted now.
- **C06.** Any report about a font was read as text left unread. A glyph drawn without its hints has been read; only a string
  whose codes were never split has not. The interpreter now says which it was, `text_unread` in its ledger, at the places where
  it gives a string up, and the converter asks that and no longer reads the kinds of its reports.

**Not taken**: a list of the reports that are harmless. It would go stale with every report added.

# 8152 — A Code 39 symbol is held to a length

Session 2993. Status: **accepted**. Finding 2480-F11. Context: MIL-STD-1189A paragraphs 4.1 and 5.2.7 (the copy
`doc/third-party-data.md` names), XFA 3.3 pages 440, 613 and 617, ISO 32000-1 Annex C, `crates/xfa-barcode/src/code39.rs`.

## What was wrong

`code39::encode` took data of any length and wrote ten elements a character; Data Matrix and PDF417 refuse past their
capacity before any work.

## What the definitions say

- MIL-STD-1189A paragraph 5.2.7: "The maximum number of encoded data characters in a single SDS message shall not exceed
  30 data characters unless otherwise specified. The total number of encoded characters shall not exceed 32 characters
  including the start and stop characters". SDS is the standard's name for the symbology (paragraph 3.19).
- Paragraph 4.1 calls it "a variable length" bar code. XFA 3.3 page 617 defines `code3Of9` by ANSI/AIM BC1-1995, which is
  not held, and `logmars` by MIL-STD-1189B; page 613 says the data "is not validated against" a template's `dataLength`,
  and page 440's Data Length column ticks nothing for either.

## Decision

- **`logmars`**, the Department of Defense's symbology, is held to paragraph 5.2.7: 32 encoded characters with the
  delimiters, so 30 of data (`LOGMARS_MOST_CHARACTERS`).
- **`code3Of9` and `code3Of9extended`** are otherwise specified, by a text not held, so their bound is this crate's own,
  and stated as a choice: the most characters a symbol at page 440's narrowest geometry (0.191 mm, ratio 2.2, one narrow
  gap: 13.6 narrow widths a character) fits across 200 inches, the largest page ISO 32000-1 Annex C recommends.
  13.6 *k* − 1 ≤ 5 080 / 0.191 gives *k* = 1 955 (`MOST_CHARACTERS`), delimiters and check character included. A longer
  symbol could be drawn whole on no such page. The count is of characters written, so an extended character that writes
  two counts two; data whose own count is past the bound is refused before any is written.
- Either is `Refusal::Capacity`, its `codewords` the characters the symbol would need.

## Cost

A `code3Of9` value of more than 1 953 characters, which no page shows whole, is refused rather than drawn off the page.

## Tests

`tests/code39.rs`: `a_logmars_message_is_held_to_thirty_data_characters`, `a_message_past_the_longest_symbol_is_refused`,
`an_extended_symbol_is_held_to_the_characters_it_writes`.

# 7622 — `cmap`'s encoding records are sorted where no glyph a code reaches changes

Session 2927. Status: **accepted**, built in `crates/pdf-font/src/sfnt_followed.rs`
(`pdf_font::sfnt_conformance::with_format_followed`, `NotFollowed::CmapOrderDraws`) and
`crates/pdf-font/src/truetype.rs` (`in_turn`, the code table's last tier, which the proof asks),
answered at the converter by `crates/pdf-archive-convert/src/sfnt_format.rs` under the rewrite
`sfnt-font-format-followed`. Context: ADRs 7429 and 7557, and ADR 7621 beside it. Clauses: ISO 19005-2
section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124) and §9.6.5.4. The `cmap`
pages of the TrueType Reference Manual's chapter 6 and of the OpenType specification 1.9.1, read on
their sites and paraphrased (`doc/third-party-data.md`).

## The question

ADR 7429's census found 22 programs whose first departure is `cmap`'s encoding records out of
ascending order of platform and encoding. Is a re-sort of the records a remedy that invents nothing?

## What the texts say

- **Both `cmap` pages** sort the records by platform and then by encoding; OpenType adds the
  subtable's language as a third key, which the Manual does not, so ADR 7429 does not judge it.
- **Both leave the choice of subtable to the reader.** The Manual has only one subtable used at a
  time and the parsing software decide which; OpenType has an application select one and ignore the
  others, consistently. Neither text gives the position of a record a meaning: a reader names the
  subtable it wants by its platform and encoding, as §9.6.5.4 does, by `(3, 1)`, `(1, 0)` and `(3, 0)`.
- **A record holds an offset from the table's start.** So does every subtable, and the Manual notes
  two records may name one subtable's data.

## Decision

**The records are sorted, stably, each moving whole.** A record's eight bytes are its platform, its
encoding and its subtable's offset, counted from the start of `cmap`; moving the record moves nothing
else, so no offset is rewritten and every subtable keeps its bytes and its place, a shared one
included. Stable, so two records naming the same pair keep the producer's order and a reader that
takes the first of a pair takes the same one. Not by language: one text's key, which ADR 7429 does
not judge, and a sort on it would be a choice no departure asks for.

**Where the order is read, it is proved unread.** One reader in this tree does take record order as
meaning: the code table's last tier (`truetype::as_character`, the mapping of this processor's choosing
for a code §9.6.5.4's rules leave unmapped) asks every subtable in the records' order, through
`read-fonts`' `Cmap::map_codepoint`. A simple font's code table holds the 256 single-byte codes, and
the sort is refused (`NotFollowed::CmapOrderDraws`, naming the code) where `truetype::in_turn` — that
tier's reading, one function for both — answers any of them otherwise once sorted. That is the
common case for a (3, 1) record listed before a (1, 0) one: code 0xC4 is `Ä` to the Unicode subtable
and `ƒ` to the Mac Roman one. The refusal keeps what this reader draws; it is not a reading of the
texts, which give the order no meaning.

**What is proved.** `cmap`'s first four bytes and every byte after the records the same, its records
the same multiset in ascending order, every other table the same (ADR 7557), the 256 codes' glyphs in
turn the same, and the result judged again.

## Considered and not taken

- **Refusing every order.** The order means nothing to the texts, and the converter's report would
  name a departure it could restate with every glyph kept.
- **Proving the whole Unicode range in turn.** Nothing in this tree asks a code past 255 in turn,
  and a (1, 0) subtable maps the same 256 numbers as Latin-1 to other letters, so the wider proof
  refuses fonts whose drawing the sort leaves alone.

## Consequences

- A program whose only departures are the directory's, composite bit 4 and its record order is
  written; one whose sort would change a code's glyph in turn stays refused, by that code.
- Reopened by a text giving the order a meaning, or by another reader here asking subtables in turn.

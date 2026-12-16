# 7942 — XFA's lines broken by UAX #14 beyond Latin, with combining marks

Session 2967. Status: **accepted**. Context: ADR 7925 (UAX #14 over the Latin classes). It reads
XFA 3.3 page 56 and UAX #14 revision 57 with `LineBreak.txt` 18.0.0 and `EastAsianWidth.txt`
18.0.0, and moves no ISO 32000-2 ledger row.

## What is read

`text::classes` holds two tables: each code point's `Line_Break` class, as ranges, for every code
point `LineBreak.txt` lists in Greek, Cyrillic (with its Supplement and Extended-A, -B and -C), the
combining marks' blocks (Combining Diacritical Marks and its Extended and Supplement, for Symbols,
Combining Half Marks), the CJK blocks (radicals, description characters, symbols and punctuation,
kana, Bopomofo, Kanbun, strokes, enclosed and compatibility forms, the unified ideographs and
Extension A, compatibility ideographs and forms, half-width and full-width forms, planes 2 and
3) and the South-East Asian scripts (Thai, Lao, Myanmar and its Extended-A and -B, Khmer and its
Symbols, Tai Le, New Tai Lue, Tai Tham, Tai Viet); and which of them are East Asian. Both were
generated from the files and checked against them, all 162 632 code points, by a script outside
the tree. A code point neither file lists stays unread, and a broken record holding one stays
declined by name.

## `LB1`'s resolutions, as the annex directs "in the absence of such criteria"

- `SA` is `CM` where its general category is `Mn` or `Mc` and `AL` otherwise. With no dictionary
  of these scripts' words, a Thai, Lao, Myanmar or Khmer word holds no break, and a line breaks at
  its spaces. A dictionary is the annex's other route and stays a choice not taken.
- `CJ` is `NS`: CSS's strict line breaking, by the annex's table. Small kana and U+30FC do not
  start a line.
- `AI` stays `AL`, as ADR 7925 took it.

## The rules taken

- **`LB9` and `LB10`** when the text is classified: a `CM` after any read class but `SP` is joined
  to the character before it, which the later rules see alone, and no break falls before it; a
  remaining `CM` is `AL` with width `Na`. The emergency break between characters (page 58) does
  not separate a mark from its base either.
- **`LB16`** `(CL | CP) SP* × NS`; **`LB21`**'s `× NS`; **`LB23a`**'s `PR × ID` and `ID × PO`.
- **`LB19a`** and **`LB30`** now read the East Asian table: curly quotation marks between
  ideographs break outside them, and a letter before a wide opening bracket may break.

Tests are the annex's own: section 5.1's `CM` examples (U+0021 U+20E4 "treated as EX", U+3033
with U+3035, U+034F ignored), its `CJ`, `NS`, `OP` and `CL` characters, `LB16`, `LB19a`, `LB23a`
and `LB30` each by its formula, Greek, Cyrillic and Thai words.

## Left

Hangul (`JL`, `JV`, `JT`, `H2`, `H3`), Hebrew (`HL`), the Brahmic classes, emoji (`EB`, `EM`,
`RI`), `ZW`, `ZWJ`, `WJ`, the hard breaks, and the soft hyphen's displayed hyphen.

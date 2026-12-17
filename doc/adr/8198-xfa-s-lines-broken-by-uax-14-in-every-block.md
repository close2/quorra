# 8198 — XFA's lines broken by UAX #14 in every block

Session 2999. Status: **accepted**. Context: ADR 7925 (UAX #14 over the Latin classes), ADRs 7942,
7981, 8014, 8054, 8094 and 8135 (the generated table). It reads XFA 3.3 page 56 and UAX #14
revision 57 with `LineBreak.txt`, `EastAsianWidth.txt`, `Blocks.txt` and `emoji-data.txt` 18.0.0,
and moves no ISO 32000-2 ledger row.

## What is read

`text::classes`'s table now holds every code point `LineBreak.txt` lists in every block
`Blocks.txt` names but six: Basic Latin, Latin-1 Supplement and Latin Extended-A, which the
module's own match reads (their controls stay unread), and the three surrogate blocks, which hold
no `char`. General Punctuation is read but for U+2028 and U+2029, `BK`, which end a record before
the module sees it (page 278); Specials but for U+FFFC, which the match reads as `CB`. U+200B,
U+200D and U+2060 stay with the match too. That is 192 blocks more: Glagolitic and its Supplement,
Coptic, Gothic, Latin Extended-B to -G and Additional, IPA, the symbol, arrow, mathematical and
box-drawing blocks, Yi, Linear A and B, Cuneiform, the Egyptian and Anatolian hieroglyphs, the
scripts of South and South-East Asia ADR 8135 left, from Limbu and Lepcha to Tolong Siki, the private use areas, and the rest.

The table grows from 1 195 to 1 963 class ranges, from 110 to 132 East Asian ranges, and keeps its
25 pictographic ranges; it becomes a `static`, past clippy's size for a `const` array. The script
that grew it, outside the tree, first regenerated the 146 blocks of ADR 8135 and reproduced the
old table with 0 disagreements; the new table checks against the files at 355 116 code points, 0
disagreements, every listed code point of every block read, and a planted wrong class (U+2D70 as
`AL`, where the file says `BA`) was named.

The new code points bring no class the module lacks. `LB1` resolves the 137 468 `XX` code points
of the private use areas, and 455 `AI`, to `AL`; Ahom's 52 `SA` to `CM` (`Mn`, `Mc`) or `AL`; and
the Small Kana Extension's 10 `CJ` to `NS`. A test holds the table to the match wherever both read
a character, and a test breaks at a space after the first `AL` letter of each new block.

## Left

A code point `LineBreak.txt` does not list (an unassigned one, U+0378 in the tests), the controls
of Basic Latin and Latin-1, and the hard breaks stay unread, and a broken record holding one stays
declined by name.

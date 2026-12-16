# 7981 — XFA's lines broken by UAX #14 in Hangul, Hebrew, the Brahmic scripts and emoji, with the soft hyphen

Session 2972. Status: **accepted**. Context: ADR 7925 (UAX #14 over the Latin classes), ADR 7942
(beyond Latin, the generated table). It reads XFA 3.3 pages 56 and 65–66 and UAX #14 revision 57
with `LineBreak.txt`, `EastAsianWidth.txt` and `emoji-data.txt` 18.0.0, and moves no ISO 32000-2
ledger row.

## What is read

`text::classes`'s table grows the way ADR 7942 made it, by a script outside the tree: every code
point `LineBreak.txt` lists in Hebrew and Alphabetic Presentation Forms; the Brahmic blocks
(Devanagari and its Extended and Extended-A, Bengali, Gurmukhi, Gujarati, Oriya, Tamil, Telugu,
Kannada, Malayalam, Sinhala, Tibetan, Vedic Extensions, Common Indic Number Forms, and every block
holding an `AK`, `AP`, `AS`, `VI` or `VF`: Balinese, Sundanese and its Supplement, Batak, Javanese,
Cham, Brahmi, Grantha, Tulu-Tigalari, Dives Akuru, Kawi, Makasar, Gurung Khema); the Hangul blocks;
and the blocks emoji are drawn from, with the variation selectors and the tags. 99 blocks, 940
class ranges, 106 East Asian ranges and 25 ranges of `[\p{Extended_Pictographic}&\p{Cn}]`; checked
against the files, 180 412 code points, 0 disagreements, and every code point of the fourteen
new classes is read. The 11 172 precomposed Hangul syllables are classed by their arithmetic (the
Unicode Standard's section 3.12: LV where the index from U+AC00 is a multiple of 28), which the
check compared with `LineBreak.txt` one by one. The match reads U+00AD (`HH`), U+200B (`ZW`),
U+200C (`CM`), U+200D (`ZWJ`), U+2060 and U+FEFF (`WJ`) and U+25CC (`AL`, `LB28a`'s `[◌]`).
Arabic and the scripts not named stay unread, and a broken record holding one stays declined.

## The rules taken

`LB7`'s `× ZW`, `LB8`, `LB8a` (a flag on the character after a joiner, joined or not), `LB9` and
`LB10` with `ZWJ` as `CM` and `ZW` among the bases they exclude, `LB11`, `ZW` and `WJ` in
`LB15a`, `LB15b` and `LB20a`, `HL` wherever `AL | HL` is written, `LB21a`, `LB21b`, `EB` and `EM`
in `LB23a`, `LB26`, `LB27`, `LB28a`, `LB30a` (a count of the regional indicators in a row) and
`LB30b`. `LB20` (`CB`) alone among `LB7` to `LB31` is left; no character read holds `CB`. Hangul
keeps the annex's default, `ID`-like syllables, not the `AL` tailoring for space-separated Korean.

## The soft hyphen

`LineBreak.txt` 18.0.0 makes U+00AD `HH`, not `BA` (revision 57's change 187-C45): `LB21`'s
`× HH` holds it to the word before it, and a break follows it. UAX #14 section 5.4: "If the line
is broken at that point, then whatever mechanism is appropriate for intraword line breaks should
be invoked". For XFA that mechanism is page 66's: "hyphenation is indicated by a hyphenation mark
affixed to the end (in the current flow direction) of the line where the leading part of the word
is located". So `text::shown` drops every soft hyphen from what a line draws and measures, and
puts the mark in place of one the line breaks right after: a line that ends inside the record,
at no tab and before no white space. Plain, tabbed and rich text all pass through it.

**A choice:** the mark is U+002D HYPHEN-MINUS. Page 66 names no character and section 5.4 lists
shapes "as appropriate for the situation"; U+002D is the one every simple font's encoding holds.
No spelling changes (section 5.4's "Druk- / ker") without a dictionary.

## The page-aligned leader, left

Page 65's `leaderAlignment` `page`: the leader "is aligned as though it started at the right edge
of the page". A node's page position is known only after `layout::absolute`, while its leader's
repetitions are expanded when its text is measured, and neither `TextRun` nor `Node` keeps the
leader's pattern, cycle and room; `pdf-model`'s drawing tests build both literally. It needs a
public field that carries the leader to a pass after `absolute`, or that pass's own record, and
rotation by a multiple of 90 degrees ("aligns with the edge that corresponds"). Its decline now
cites page 65.

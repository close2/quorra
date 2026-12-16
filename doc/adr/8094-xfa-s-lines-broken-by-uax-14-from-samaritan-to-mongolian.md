# 8094 — XFA's lines broken by UAX #14 in Samaritan, Mandaic, Cherokee, the Canadian syllabics, Ogham, Runic and Mongolian

Session 2986. Status: **accepted**. Context: ADR 7925 (UAX #14 over the Latin classes), ADRs 7942,
7981, 8014 and 8054 (the generated table). It reads XFA 3.3 page 56 and UAX #14 revision 57 with
`LineBreak.txt`, `EastAsianWidth.txt` and `emoji-data.txt` 18.0.0, and moves no ISO 32000-2 ledger
row.

## What is read

`text::classes`'s table grows the way ADR 8054 grew it, by the same script outside the tree. It
now holds every code point `LineBreak.txt` lists in Samaritan; Mandaic; Cherokee and Cherokee
Supplement; Unified Canadian Aboriginal Syllabics with its Extended and Extended-A; Ogham; Runic;
and Mongolian and Mongolian Supplement: 11 blocks more, 131 in all. That is 1 138 class ranges; the
East Asian and pictographic ranges are unchanged at 106 and 25. Checked against the three files:
184 122 code points, 0 disagreements, and every listed code point of the new blocks is read. The
check was calibrated by planting one wrong class (U+1806 as `BA`), which it named.

The 1 277 new code points hold no class the table did not already have: `AL` (1 208), `CM` (31:
the Samaritan and Mandaic marks, Mongolian's four free variation selectors and its three Ali Gali
combining letters), `BB` (14: the Mongolian todo soft hyphen and the 13 birgas of the Supplement), `NU`
(10, the Mongolian digits), `BA` (6: the Ogham space mark, three Runic punctuation marks, and the
Mongolian colon and four dots), `EX` (4: the Mongolian and Manchu commas and full stops), `HH` (the Canadian syllabics hyphen), `OP` and
`CL` (the Ogham feather marks) and `GL` (the Mongolian vowel separator). Each is read as the file
gives it.

## Left

Tifinagh, Vai, Bamum, Tangut, Khitan and every other block not named in `classes.rs` stay unread,
and a broken record holding one stays declined by name. The tests' "unread" example moves from
Samaritan to Tifinagh.

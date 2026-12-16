# 8135 — XFA's lines broken by UAX #14 from Tifinagh to Khitan and nine more scripts

Session 2991. Status: **accepted**. Context: ADR 7925 (UAX #14 over the Latin classes), ADRs 7942,
7981, 8014, 8054 and 8094 (the generated table). It reads XFA 3.3 page 56 and UAX #14 revision 57
with `LineBreak.txt`, `EastAsianWidth.txt` and `emoji-data.txt` 18.0.0, and moves no ISO 32000-2
ledger row.

## What is read

`text::classes`'s table grows the way ADR 8094 grew it, by the same script outside the tree. It
now holds every code point `LineBreak.txt` lists in Tifinagh; Vai; Bamum and Bamum Supplement;
Tangut, Tangut Components and Tangut Supplement; Khitan Small Script; Ideographic Symbols and
Punctuation; Osmanya; Pahawh Hmong; Miao; Nyiakeng Puachue Hmong; Wancho; and Adlam: 15 blocks
more, 146 in all. That is 1 195 class ranges (57 more), 110 East Asian ranges (4 more) and the
pictographic ranges unchanged at 25. Regenerating the previous 131 blocks from the same script
reproduced the old tables byte for byte before anything was added. Checked against the three
files: 193 105 code points, 0 disagreements, and every listed code point of the new blocks is
read. The check was calibrated by planting one wrong class (U+16FE4 as `AL`, where the file says
`GL`), which it named.

The 8 983 new code points hold no class the table did not already have: `ID` (6 948: the Tangut
ideographs, components and supplement), `AL` (1 862), `CM` (90), `NU` (60), `BA` (12: among them
the Tifinagh separator mark, the Vai comma and question mark and three Pahawh Hmong signs), `NS`
(6: among them the Tangut, Nushu and Old Chinese marks of the Ideographic Symbols and
Punctuation), `OP` (2), and one each of `EX` (the Vai full stop), `GL` (the Khitan small script filler) and `PR`. Each is
read as the file gives it.

## Left

Glagolitic, Coptic, Gothic and every other block not named in `classes.rs` stay unread, and a
broken record holding one stays declined by name. The tests' "unread" example moves from
Tifinagh to Glagolitic (U+2C00 and U+2C01, `AL`).

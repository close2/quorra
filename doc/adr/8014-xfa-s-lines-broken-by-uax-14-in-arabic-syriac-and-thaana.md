# 8014 — XFA's lines broken by UAX #14 in Arabic, Syriac and Thaana

Session 2976. Status: **accepted**. Context: ADR 7925 (UAX #14 over the Latin classes), ADRs 7942
and 7981 (the generated table). It reads XFA 3.3 page 56 and UAX #14 revision 57 with
`LineBreak.txt`, `EastAsianWidth.txt` and `emoji-data.txt` 18.0.0, and moves no ISO 32000-2 ledger
row.

## What is read

`text::classes`'s table grows the way ADRs 7942 and 7981 grew it, by the same script outside the
tree. It now holds every code point `LineBreak.txt` lists in Arabic, Arabic Supplement, Arabic
Extended-A, -B and -C, Arabic Presentation Forms-A and -B, Arabic Mathematical Alphabetic Symbols,
Syriac, Syriac Supplement and Thaana: 11 blocks more, 110 in all. That is 1 033 class ranges; the
East Asian and pictographic ranges are unchanged at 106 and 25. Checked against the three files:
181 992 code points, 0 disagreements, and every listed code point of the new blocks is read. The
check was calibrated by planting one wrong class (U+0660–U+0669 as `AL`), which it named ten times.

The new blocks hold no class the table did not already have: `AL`, `CM` (the harakat, the
Syriac and Thaana vowel marks, the Arabic letter mark), `NU` (the Arabic-Indic and Extended
Arabic-Indic digits, the decimal and thousands separators, the number signs U+0600–U+0605), `PO`
(the percent, per-mille and Afghani signs, the rial sign), `IS` (the Arabic comma and date
separator), `EX` (the Arabic full stop, semicolon and question mark), `BA`, and `OP`/`CL` for the ornate parentheses —
U+FD3F `OP` and U+FD3E `CL`, as the file gives them for text read right to left. U+FEFF (`WJ`), in
Presentation Forms-B, stays out of the table: `text`'s own match reads it, as before.

## The rules

No rule is added: every rule these classes reach is already taken (`LB9`, `LB13`, `LB14`, `LB18`,
`LB25`, `LB28`). The test is one Arabic example per rule they reach. Shaping (the joining forms)
and bidi ordering are not line breaking, and are not this table's.

## Left

Armenian, Georgian, Ethiopic, N'Ko, Samaritan, Mandaic, the Canadian syllabics, Mongolian and every
other block not named in `classes.rs` stay unread, and a broken record holding one stays declined
by name. The old tests' "unread" example moves from Arabic to Armenian.

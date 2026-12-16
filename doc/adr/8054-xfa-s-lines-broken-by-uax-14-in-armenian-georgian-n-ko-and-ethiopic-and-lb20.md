# 8054 — XFA's lines broken by UAX #14 in Armenian, Georgian, N'Ko and Ethiopic, and LB20

Session 2981. Status: **accepted**. Context: ADR 7925 (UAX #14 over the Latin classes), ADRs 7942,
7981 and 8014 (the generated table). It reads XFA 3.3 page 56 and UAX #14 revision 57 with
`LineBreak.txt`, `EastAsianWidth.txt` and `emoji-data.txt` 18.0.0, and moves no ISO 32000-2 ledger
row.

## What is read

`text::classes`'s table grows the way ADR 8014 grew it, by the same script outside the tree. It
now holds every code point `LineBreak.txt` lists in Armenian; Georgian, Georgian Supplement and
Georgian Extended; N'Ko; and Ethiopic, Ethiopic Supplement, Extended, Extended-A and Extended-B:
10 blocks more, 120 in all. That is 1 094 class ranges; the East Asian and pictographic ranges are
unchanged at 106 and 25. Checked against the three files: 182 845 code points, 0 disagreements,
and every listed code point of the new blocks is read. The check was calibrated by planting one
wrong class (U+0589 as `EX`), which it named.

The 853 new code points hold no class the table did not already have: `AL` (822), `CM` (13: the
N'Ko combining marks and dantayalan, and the Ethiopic gemination and vowel length marks), `NU` (10, the N'Ko digits), `PR` (3: the Armenian dram sign and
the N'Ko dorome and taman signs), `IS` (2: the Armenian full stop and the N'Ko comma), `HH` (the
Armenian hyphen), `EX` (the N'Ko exclamation mark) and `BA` (the Ethiopic wordspace). The
Ethiopic full stop and the other Ethiopic punctuation are `AL` in the file, and are read as it gives
them.

## LB20

UAX #14 revision 57: "LB20 Break before and after unresolved CB. ÷ CB CB ÷ Conditional breaks
should be resolved external to the line breaking rules. However, the default action is to treat
unresolved CB as breaking before and after." `CB`'s only member is U+FFFC OBJECT REPLACEMENT
CHARACTER, whose entry says object-specific behaviour "is best implemented by querying the object
itself". LB1 lists `CB` among the classes resolved "depending on criteria outside the scope of this
algorithm", and its default table resolves `AI`, `SG`, `XX`, `SA` and `CJ` but not `CB`. A plain
text value holds no object to query — an XFA embedded object is rich text's `xfa:embed`, which
rich text's layout reads, not a character — so U+FFFC stays unresolved and `LB20` takes it: a break
on each side, decided before `LB21` would hold a `BA`, `HY` or `NS` after it. `LB20a`'s word-initial
hyphen now counts `CB` among what may stand before the hyphen, as its pattern states. With this
every rule from `LB7` to `LB31` is taken.

## Left

Samaritan, Mandaic, the Canadian syllabics, Mongolian, Cherokee, Runic, Ogham and every other block
not named in `classes.rs` stay unread, and a broken record holding one stays declined by name. The
tests' "unread" example moves from Armenian to Samaritan.

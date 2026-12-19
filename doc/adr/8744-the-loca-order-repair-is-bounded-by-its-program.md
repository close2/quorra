# 8744 — The `loca` order repair is bounded by the program it repairs

Session 3068. Status: **accepted** and **built**. Context: ISO 32000-2 §9.9 Table 124; ISO/IEC
14496-22's `loca`; review 2492 finding U11 (its `repaired_loca_order` half).
Code: `crates/pdf-font/src/sfnt.rs` (`repaired_loca_order`).
Test: `pdf-font`
`truetype::truetype_encoding_tests::a_loca_repeating_one_large_entry_is_not_rebuilt_past_the_programs_length`.

## Question

The repair rebuilds a `loca` whose offsets do not ascend. It measures each glyph's entry from its own
bytes and copies it, and it gives a glyph that repeats a start its own copy, because an ascending `loca`
can give two glyphs no shared bytes. A `loca` alternating between one large entry and the table's end
had it measure and copy that entry once per even glyph: 2.1 GB for 65 534 glyphs over 64 KiB. The repair
is on the loading path.

## Decision

Each start is measured once, through a map from start to length. The rebuilt `glyf` may not grow past the
whole program's length. A rebuild that would do so declines, and the reader's own answer for each range
stands, as for a font this repair does not reach.

The bound is a choice, not a derivation. The `glyf` table's length is the wrong cap because the repair's
own witness repeats starts legitimately: `issue7074_reduced.pdf`'s font rebuilds 25 300 bytes from a
22 676-byte table, in a 47 208-byte program, and `issue11131_reduced.pdf`'s rebuilds 16 844 bytes of
16 844, in 32 200. The program's length leaves both their margin, and caps the plant at one program's
worth: 325 145 bytes copied of a 327 312-byte program, then declined.

**Cost.** A font that repeats a few large entries across most of its glyphs, more than doubling its
`glyf`, is left unrepaired. Its descending glyphs are then refused by the reader, as they were before
the repair existed.

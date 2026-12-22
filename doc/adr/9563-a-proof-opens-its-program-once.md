# 9563 — A proof opens its program once

Status: accepted. Session 3179. Review 3167 findings F11, F17. Clause: ISO 32000-2 §9.9. Builds on ADRs 1438, 7758.

## Context

A restated CFF program is proved by drawing every glyph of it and of its source. `cff::draw` opens the program and
reads the glyph's Private DICT, which may be as long as the program, for each: right for a page, which draws a few
dozen glyphs, and the product of two of the file's numbers for a proof. Embedding a CID-keyed face whole read its
charset once for each glyph shown.

## Decision

**`cff::Drawer` is a program opened once**, its subfonts read at first use and kept; `FDSelect` names one in a byte, so
at most 256 are. `cff::draw` is it for one glyph. Every proof over a whole program uses it: the charstring
restatement's, the re-keying's, the Type 1 conversion's and the digitless reals'. The widths reader keeps its subfonts
the same way.

**The charset is read once and asked for the first glyph that is not its own CID.**

**Not changed**: a page's drawing still opens the program for each glyph it has not drawn before. A page is bounded by
the glyphs it shows, and keeping an opened program beside the bytes it borrows is a change to the loaded font.

Tests: `hostile_cost_tests::a_restated_program_is_proved_with_each_private_dict_opened_once`,
`a_rekeyed_program_is_proved_with_each_private_dict_opened_once`;
`embed::cff::tests::a_whole_cid_keyed_face_reads_its_charset_once`.

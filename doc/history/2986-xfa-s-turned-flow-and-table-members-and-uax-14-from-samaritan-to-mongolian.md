# 2986 — XFA's turned flow and table members, and UAX #14 from Samaritan to Mongolian

2026-12-16, `pdf-viewer-lane7`, branch `round-2986` on `main` `273ea421c`. ADRs 8093 and 8094;
ADRs 8095 to 8100 and Q2487 are unused.

- **The look at round 2981's turns.** Generated pages were rendered and the turned draws compared
  with XFA 3.3 page 732's "rotated about its anchor point ... counter-clockwise". Those pages:
  `xfa_hsbc_closure` (a 90° date on the page area, reading upward from its anchor at the bottom
  left), `xfa_issue13597` page 3 (a 90° "Form" beside "941-V", and a 180° scissors whose box covers
  the same band as its unturned twin, at the line's other end) and `xfa_filled_imm1344e` page 4
  (the 90° `Line202`/`Line203` ticks, rising 1.27 mm from the phone box's underline). Each sits
  where the clause puts it, so nothing was fixed. The scissors glyph is drawn on neither side,
  because no face supplies Zapf Dingbats. That is a font matter, not a turn.
- **Turned members of flows and tables** (page 286, ADR 8093): "Flowing layout accommodates rotated
  containers by using the adjusted axes of the container". A flow member now carries its turn.
  `tb`, `lr-tb`, `rl-tb` and rows place the box it covers turned (`Node::footprint`). A table
  measures a turned cell by that box, and allots it turned: its own width is the row's height.
  `xfa_issue13584`'s two vertical headers, declined on `main`, now stand in their narrow columns.
  Nothing new is declined; ADR 8053's flow decline is gone. Tests: Example 8.16 (`lr-tb`), `tb`,
  `rl-tb` and a table cell, each expected box turned by hand from the clause. Each also asserts
  that nothing is declined, where `main` declined the member.
- **UAX #14** (page 56, ADR 8094). `text::classes` grows by 2981's script to 131 blocks, adding
  Samaritan, Mandaic, Cherokee and its Supplement, the three Canadian syllabics blocks, Ogham,
  Runic, and Mongolian and its Supplement. That is 1 138 ranges and 1 277 new code points, all in
  classes already read. The check against `LineBreak.txt`, `EastAsianWidth.txt` and
  `emoji-data.txt` 18.0.0 covers 184 122 code points with 0 disagreements, and it named a planted
  U+1806 as `BA`. One test breaks each new script by its classes. The unread example is now
  Tifinagh.
- **Census**, against round 2981's final census: the corpus's is byte for byte equal. The linked
  set loses `xfa_issue13584`'s two flow declines and their ranking line. Its verdict stays
  `producer`, held back by rich text's raised runs and a caption that is not text.
- Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz, as the brief asks;
pdf-model's walks; the census), one run on the final source, the stamps equal: fmt 0, clippy 0,
bins 0, Windows lint 0, nextest 0 (9677 of 9677; audit-diff: 0 failed, 0 expected), doc 0, conf 100,
fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0, census 0 (equal to the census
above). conf's one failure (558 of 559) was this paragraph's placeholder. This paragraph written,
conformance rerun: conf 0 (559 of 559).

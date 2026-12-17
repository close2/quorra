# 3016 — The ring's copy out lands, a last loca entry is read to glyf, and a format 6 cmap is held

2026-12-17, `pdf-viewer-lane4`, `round-3016` (`main` at 9c3accc76), a normal round (lane 4). ADR 8333;
A2489, A2501, A2502; Q2517.

- **A2502.** Round 3001's commit `1160e8189` (ADR 8213, the ring's copy out as relaxed atomic loads)
  is cherry-picked unchanged, the round's one commit. `launch-path.toml`'s `bug1815476.pdf`
  `frame_kinstructions` band moves from 42368 .. 43225 to 44178 .. 45072: 44625.0 thousand in one
  child, ±1 % rounded outwards, and a second run read 44624.8. ADR 8213's status cites A2502.
- **Q2517.** Both runs also read `PDF20_AN001-BPC.pdf`'s `peak_anon_mib` past its band (6.527 and
  6.594, ceiling 6.5, nine children spreading 5.21 to 7.49). `main`'s runs today read 5.99 to 6.41,
  so the rise is not this round's. A third run read it at 6.043, in band, and `ISO_32000-2`'s
  `peak_anon_mib` at 13.359, below its 13.5 floor. Neither band is widened; the question goes to the owner.
- **A2489.** Q2489's patch applied with `git apply --3way`; `sfnt.rs`'s doc comment on
  `repaired_font_program` met main's `repaired_cmap_searched` and was merged by hand to list all seven
  repairs. `raster_golden`'s `issue4398.pdf p1` line takes the patch's digests; ADR 8109 is accepted.
- **A2501, ADR 8333.** `pdf_font::sfnt_conformance::with_format_six_held` writes a (1, 0) format 6
  subtable whose `entryCount` passes its bytes with the entries held, proved code by code through
  `read-fonts`. The converter asks it only after `with_format_followed` refuses, and only for a
  program that `CIDFontType2` fonts with a `/CIDToGIDMap` stream alone embed. It is the new loss
  `unheld-cmap-entries`, `CONDITIONAL` on the sfnt row. `as-if-printed` and `as-shown` discard it,
  and `state-every-loss` states it, then discards. The four profiles that never discard refuse.
- **Documents moved.** Of the 359 the sfnt row fails in `doc/pdf.js` and `doc/corpora`
  (`archive_unbuilt --who`), a probe found one holding such a subtable: `issue7544`. It now converts
  under the three profiles at 2b and 4 (veraPDF passes all four outputs it was given), refused under
  `no-data-loss` and with nothing authorised. `issue4398` converts under every profile, as before.
- Teaching stages re-read whole and stamped: pdfa *The whole walk* and *Stage 1* (no correction),
  *Stage 2* (the sfnt loss beside the Type 1 one, ADR 8333 in its note); glyph *Stage 3* (no
  correction). Ledger §9.9: code, tests and note, implemented → implemented. Audit files: none.
- Left: Q2517; lane 4's Left from round 3013 (ADR 8310's or ADR 8309's), not reached.

**Gates.** `final.sh` (stamp b1fa69e47a0cadd8 at both ends): fmt, bins, windows, fuzz, nextest
(10 670 passed), audit-diff (failed 0, expected 0), doc, gates bins, `pdf-model` corpus, raster_golden
(974 held, 0 moved), drawn_while_read, both archive corpora, programs: each 0. clippy 101: the shared
sccache server reset its connections. conformance 100: this placeholder, and `sfnt_format_six.rs`'s
seven `?` defaults without a `// not a repair:` reason, which were then written. launch_path 101 on
`ISO_32000-2`'s `peak_anon_mib` alone (Q2517). Recheck after the comments (stamp 1ea94531352f04d7
at its start; Q2517's wording was corrected during it): fmt, clippy, windows, `pdf-font` nextest (757
passed), doc: each 0; conformance 100 on this placeholder alone. Conformance rerun alone after this
paragraph: see the round's report.

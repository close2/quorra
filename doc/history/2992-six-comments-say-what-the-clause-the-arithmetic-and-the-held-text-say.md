# 2992 — Six comments say what the clause, the arithmetic and the held text say

2026-12-16, `pdf-viewer-lane5`, branch `round-2992` on `main` `22c363df9`. ADR 8141 (8142 to 8148 unused); no question. Lane 5, the
second audit lane: the comment and quotation half of Q097. Each finding was re-read on `main` and all six held; no code, test or
value moved.

- **2482-I06**: the bound on 128 samples of the twelve-wave function is `h²/8 × 0.5 (24π)²` = 0.022, 5.6 levels, not 0.044 and
  eleven, and it is reached at the crests and troughs, not the inflections (`test-scenes`, `sampled_shading`'s test).
- **I08**: the page is y-up, so the axial band and the nested circles are the lower row and the mesh and the sampled shading the
  upper; `BACKGROUND_STROKES` names the upper row first; the render-gpu probe at device (15, 15) is in the mesh's quadrant.
- **I09**: the four-component and own-blending-space tests say the blend is the clause's arithmetic and the absolute levels are
  `PROCESS_INKS`'s; the quarter-ink pixel says it goes through the conversion under test. **Left**: an independent figure for it is a
  test (the first test the review names), for a round that adds one.
- **2484-P03**: the comment states the unit's bound, `frame_bits / gcd(frame_bits, 8)` bytes, true for a frame of whole bytes
  (at most 262,140); past 262,144 the wire's limit refuses the run. **Left**: refusing in Table 305's terms is a repair, for an
  Opus round.
- **P04**: `video.rs` says ITU-T H.264 is held (`doc/ITU-T-H.264-202606.pdf`, ADR 3537) and cites C.4.5.3, A.3.1 item h and A.3.2
  item f, which were read in it.
- **P05**: `client/video.rs` paraphrases ISO/IEC 14496-12 §3.1.16's sync sample without quotation marks.
- **Left of Q097**: nothing in the comment half beyond the two tests above. **Ledger**: no row changed. No owner audit file was
  edited. No teaching stage names the files.

**Gates.** `final.sh` (`-p test-scenes pdf-media-worker render-cpu render-gpu render-raster`, the five crates the six files
belong to or whose tests read `test-scenes`; the edits are comments, so the other reverse dependencies compile to the same code and
were not run), stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (706 of 706, 15 skipped; audit-diff failed 0,
expected 0), rustdoc 0, fuzz not owed (no public type changed); conformance 100, its one failure this paragraph's placeholder
(`every_record_since_the_rule_states_its_gates`). Conformance alone, rerun on this record: 0 (559 of 559).

# 2968 — A settled boundary is measured, built, and held for the owner

2026-12-16, `pdf-viewer-lane3`, branch `round-2968` on `main` `98dea3e93`. ADR 7949 (7950 to 7956
unused); Q2469. The performance lane.

- **Measured first** (ADR 7949 §1–2). A probe kept out of the tree counted, per band, the marks the exact
  union settles and those the band had settled before under the same linear part. Corpus walk, 974 first
  pages: 38 bands draw a union mark, 6 466 marks, 6 119 repeats, holding 100.04 M of 101.82 M pair
  tests; 6 096 of them on `ContentStreamNoCycleType3insideType3.pdf` (6 099 marks, three distinct, one
  band at 1 and 24 threads). Elsewhere 23 of 367 marks repeat. Where nothing repeats, `open_one`
  `instructions:u` against `main`, alternated: `issue14415.pdf` +0.069 %, `inks.pdf` and
  `rotated_ink.pdf` within the runs' spread. Two keys priced and dropped: SipHash over every point
  (1.2–1.9 %), a derived `Hash` on the glance (+0.18 %, all the hasher's rounds).
- **Built, then held**: a band's settled boundaries held by a glance and placed for the same points under
  the same linear part, moved by where the first points trace. The Type 3 page: 31.27 G → 2.96 G
  (−90.5 %). Its exactness test passed (boundaries differ in bits, no pixel's level does); on the page
  one pixel of 504 000 moves one level in two channels, and `raster_golden` named that page alone.
  The brief asked that no page move and that `render-cpu`'s exactness not be traded, so the
  orchestrator dropped the construction from the round and put the move to the owner as Q2469
  (recommendation: yes). The session worked in `~/scratch/agent/r2968/`, which keeps the build whole as placed-built.patch with placed-built.rs.
- **What lands**: ADRs 7949 (the numbers, the construction held) and 7917 (still deferred, pointing at
  them), and Q2469. No code. **Ledger**: no row moved. No stage re-read or stamped: `render-cpu` is
  `main`'s, so Stage 5 of `how-a-page-lands-on-the-screen.md` rests on unchanged files.
- **Left**: Q2469 and Q2460, both the owner's.

**Gates.** The built tree's `final.sh` (`render-cpu` and its 35 reverse dependencies, stamps equal) read
fmt, clippy, bins, Windows lint, nextest (9834 passed), rustdoc, audit-diff, corpus walk and fuzz 0, and
raster_golden 101 on the Type 3 page alone. On the tree as it lands, rerun for what the drop touches,
stamps equal: fmt 0, `render-cpu` clippy 0, sandbox bins 0, `render-cpu` nextest 0 (339 passed;
audit-diff 0 failed, 0 expected), raster_golden 0 against `main`'s digests (974 held, 0 moved; strips as
on `main`), then conformance on this record: 100 first (`evidence`: the patch's scratch path named as
evidence), 0 once it was named as where the session worked.

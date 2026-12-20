# 3096 — A symbolic font's encoding removal keeps the PDF/UA claim

2026-12-20, `pdf-viewer-lane4`, `round-3096` stacked on `round-3093` (5165de51e), a normal round (lane 4). ADR 8966
(8967 to 8973 unused); question Q2596.

- **The reading.** Round 3090's walk named `symbolic-truetype-encoding-removed` as the only loss of the PDF/UA claim on 8
  inputs per PDF/A-2 level, and asked whether a `/ToUnicode` mapping every shown code keeps each value under §9.10.2's
  priority. A census of the 526 samples finds the removal's fonts are, on every veraPDF `pass` input, `/SegoeUI`:
  unembedded, flagged symbolic, `/WinAnsiEncoding`, no `/ToUnicode`, named by the form's `/DR` alone, and no
  resource dictionary beneath a page names it. The `/ToUnicode` route cannot arise where a claim could cross: part 1
  section 7.21.6 and part 2 section 8.4.5.7 say "Symbolic TrueType fonts shall not contain an Encoding entry in the font
  dictionary", and `pdfua::check` reads that over every font beneath a page, so such a font shown on a page already
  leaves the part unmet.
- **Built (ADR 8966).** `accessibility::unshown` no longer names the removal where the source meets its part: no code is
  shown in a font it reaches, and §9.10.2's methods each map a character code. Unmet, it stays named beside the
  shortfall.
- **Tests** (`tests/archive/pdf_ua.rs`, 2): a tagged part 1 document whose `/DR` face states the encoding keeps the
  claim at 2b, 2u and 2a (fails before: claim cut); a shown face stating it with a complete `/ToUnicode` is cut with
  `SymbolicEncoding` unmet and the removal named.
- **Corpus.** `pdf_ua_claim`'s archive walk (gates worker rebuilt before each arm): before 2a (a) 162 (b) 56, 2b and 2u
  (a) 163 (b) 56, 4 (a) 50 (b) 172; after 2a 170/48, 2b and 2u 171/48, 4 unchanged; refusals equal, no third outcome.
- **The tagging question** (round 3093's left item 1) is Q2596, recommending yes: neither answer loses strictly less
  under ADR 1942's rule, because taking `tagging-of-preserved-marks` keeps the marks on an appended page and cuts a
  PDF/UA claim the discard keeps. `doc/profiles/as-if-printed.toml` is unchanged.
- `doc/todo/81`'s "What remains" paragraph says what is. Ledger: no row moves (§9.10.2, §9.10.3 `implemented`; ISO
  14289 has no rows). Teaching: `how-a-document-becomes-pdfa.md` Stage 2 re-read whole and stamped; what it says of
  `accessibility::unshown` stands, so nothing in it changed.
- Left: Q2596's answer; naming which 8 inputs moved needs the walk to print kept inputs, which it does not.

**Gates.** Before the run: fmt 0, clippy `pdf-archive-convert` 0, doc 0. `final.sh` over `pdf-archive-convert` and its
14 reverse dependencies, at `round-3093` 5165de51e (stamp `d7d0610f73523e61` at start and end): fmt 0, clippy 0, bins 0,
windows 0, nextest 0 (3764 passed, 45 skipped; audit-diff: failed 0, expected 0, the manifest unchanged), doc 0, conf
100: the teaching stamp check named Stage 2, which was then re-read and stamped, and conformance (`records` left out)
rerun alone on the final source (stamp `37dd6d894f011cf8`, differing by `stamps.tsv` and this record): 0, 562 passed.
No hardware test was run; the GPU suites are owed to the merge. After this paragraph was written, `cargo nextest run -p
conformance --test records` was run alone.

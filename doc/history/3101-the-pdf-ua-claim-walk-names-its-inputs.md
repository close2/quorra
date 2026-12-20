# 3101 — The PDF/UA claim walk names its inputs

2026-12-20, `pdf-viewer-lane4`, `round-3101` stacked on `round-3096` (066178792), a normal round (lane 4). No ADR
(9006 to 9013 unused); no question.

- **Built.** The shared PDF/UA corpus walk (`pdf-transform`'s `tests/pdf_ua_claim/shared.rs`, which both crates' walks
  run) prints, after its counts, one line per input and operation: `kept` with the archival rewrites the conversion
  made, `removed` with each loss by a short name (an archival rewrite by its stable word), `refused` with the
  sentence, or `(c)`. The archive's walk reads the rewrites from `Conversion::decided`; a seam verb names none.
- **The named list.** The archive walk on this branch: 2a (a) 170 (b) 48 refused 20, 2b and 2u (a) 171 (b) 48 refused
  19, 4 (a) 50 (b) 172 refused 16, (c) 0 — round 3096's after, unchanged. The inputs kept across
  `symbolic-truetype-encoding-removed`, the same 8 at 2b, 2u and 2a, are round 3096's 8: under
  `verapdf-corpus/PDF_UA-1/`, `7.18 Annotations/7.18.1 General/7.18.1-t01-pass-b`, `7.18.1-t03-pass-a`, `-b` and `-d`,
  `7.18.3 Tab order/7-18.3-t01-pass-a`, `7.18.4 Forms/7.18.4-t01-pass-a`, and `7.2 Text/7.2-t25-pass-a` and `-b`.
  Every removal at 2b names `file-header`; at 4 all but one, which adds `truetype-cmap-restated`.
- **The next owed item: none built.** `doc/todo/72` section 3 owes nothing but Q2596's question, which waits for the
  owner. `doc/todo/66`: `tools/state.sh remedies` finds no unbuilt answer for `only-metadata-loss`, `as-if-printed` or
  `as-shown` at any target; the unbuilt answers are `keep-everything`'s, `no-data-loss`'s and `state-every-loss`'s
  `preserve` and `supply` rows. Over the veraPDF corpus (round 3088's sweep) the lower-bound profiles' remaining
  `not-built-yet` sites in 66's families are argued refusals: `destination-profile-class-and-colour-space`'s witness
  `6-2-3-t03-fail-a` is a profile this reader draws through (ADR 2007), `configuration-names`'s is a name two
  configurations share (ADR 1952), `cid-system-info-agrees-with-the-cmap`'s name three collections (ADR 8486), and
  the write modes are the operator's (ADR 8487). So no entry a remedy can build reaches a document, and no corpus
  verdict was asked to move.
- `doc/todo/66` rewritten as *what is*: the colour, graphics state and optional content families were described as
  open while built (ADRs 1952, 1964, 1965, 1978, 2034, 2035); the 4f `preserve` of a transfer function is named as
  unbuilt, with why. Ledger: no row moves. No owner audit file edited.
- Left: Q2596's answer; the 4f transfer-function `preserve` needs a file format for a function the file states only
  as PDF objects, an argument before a build.

**Gates.** Before the run: fmt 0, clippy `pdf-archive-convert` and `pdf-transform` 0. `final.sh` over both and the 13
other reverse dependencies of `pdf-transform`, at `round-3096` 066178792 (stamp `e68983a5526224b0` at start and end):
fmt 0, clippy 0, bins 0, windows 0, nextest 0 (3764 passed, 45 skipped; audit-diff: failed 0, expected 0, the manifest
unchanged), doc 0, conf 0 (562 passed, `records` left out), fuzz 0. The corpus walk ran alone before it, on the same
source. No hardware test was run; the GPU suites are owed to the merge. After this paragraph was written, `cargo
nextest run -p conformance --test records` was run alone.

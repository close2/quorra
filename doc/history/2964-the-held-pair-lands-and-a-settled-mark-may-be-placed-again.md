# 2964 — The held pair lands, and a settled mark may be placed again

2026-12-16, `pdf-viewer-lane3`, branch `round-2964` on `main` `b20bcf361`. ADR 7917 (7918 to 7924
unused); no question. The performance lane.

- **The held pair, applied**: round 2959's two rebased patches (`held-rebased-patches/`, branch
  `held-rebase` of its bundle) onto `main` with `git apply --index`, both clean; their messages are kept
  as sections of the merge message. Rounds 2834 and 2841's content: `raster_gpu`'s `PipelineStore` keeps
  a `OnceLock` per pipeline in place of `main`'s in-flight map (ADR 7878), the release archives carry
  every crate's notice, and `quorra --licences` prints them (ADRs 6877 to 6879, 6933, 6934).
- **Rows by symbol.** No row of either walk was outside its band; the walk judged 9 of `turn_path`'s
  36 figures, the machine at loads 15 to 195. `personwithdog.pdf` p1, measured alone at loads of 105 to
  279 (other lanes), read nothing by wall, so by symbol: callgrind of the turn probe, one child an arm,
  round 2959's `turn.main` and `turn.held` (the pair's A/B; `raster-gpu` unchanged on `main` since):
  15.203 → 14.915 G. The pipeline store −120 k, document and scene −2.6 k, `raster_gpu`'s other
  symbols +6.4 k, wgpu and the driver +18.9 k; the rest is the harness's wall-scaled threads (rayon's
  idle `steal` and epoch −236 M, the clock sampler's sysfs reads). The pair adds no work to a turn.
- **The exact union on pixel-sized marks** (ADR 7917, deferred). On a mark a pixel and a half high
  every pixel is a partial pixel, so exactness is most visible where it is dearest; §10.7.2's flatness,
  §10.7.3's smoothness and §10.7.4's glyph permission each permit a cheaper *answer*, none a cheaper way
  to the same one. The construction argued: a tiling copy's mark is the first copy's translated, so the
  boundary `settle_as` finds is cached per draw, keyed by the user-space mark, the linear part and the
  stroke, and placed again by translation — exact up to the `f32` tracing's own rounding. Bound: 28.6 G
  of the page's 31.4 G. Not built: the hit rate across copies and the key's cost on pages where nothing
  repeats are unmeasured, and a bound is not a benchmark.
- **Ledger**: no row moved; no code beyond the pair changed. No stage re-read or stamped here (the
  stamp check passes on the pair's `stamps.tsv`).
- **Left**: ADR 7917's construction with its benchmark (`open_one` on the Type 3 page, `callgrind` on
  `inks.pdf`) and its exactness test against the set walk; Q2460's answer.

**Gates.** `final.sh` over `-p raster-gpu -p raster -p quorra-draw -p render-raster -p viewer-device -p
viewer-gtk -p viewer-qt -p viewer-ui` (the pair's crates and every reverse dependency), one run, start and
end stamps equal: fmt 0, clippy 0, worker bins 0, Windows lint 0, nextest 0 (1564 passed, 16 skipped;
audit-diff 0 failed, 0 expected), rustdoc 0, programs 0, turn_path 0 (36 banded, 9 judged, 0 outside),
launch_path 0 (6 documents, 49 figures banded, 0 outside), fuzz 0. conformance 100, on this record's
placeholder Gates paragraph alone (`records`' gates rule); rerun alone on the record as it stands: 0.

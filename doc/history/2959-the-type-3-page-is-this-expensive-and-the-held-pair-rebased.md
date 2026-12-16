# 2959 — The Type 3 page is this expensive, and the held pair is rebased and read by symbol

2026-12-16, `pdf-viewer-lane3`, branch `round-2959` on `main` `c36950895`. ADRs 7877 and 7878 (7879 to 7884
unused); Q2460. A perf round; no crate changed in this tree.

- **`ContentStreamNoCycleType3insideType3.pdf`, re-derived** (ADR 7877). `examples/open_one` at scale 1,
  release with line tables, alternated: `7ded17cd9` 31.426 / 31.419 G user instructions, `main` 31.430 /
  31.417 G — **no regression**; 6.2 to 6.4 s alone on 1.04 processors. By symbol (callgrind, 32.53 G): the
  open 0.3 ms, the interpretation 11 to 25 ms, and **91.1 % `area::union::Union::settle_as`**, the exact
  union (ADR 2122) of 6 104 stroked glyphs: 3 052 tiling cells under two pixels by one, each stroking `ba`
  1.4 pixels high with a 0.36-pixel pen (§9.6.4 c), §8.7.3.1); `Pairs::compare` 45.3 %, the sorts ~17 %.
  The walk's 45.8 s was those six seconds at loads of 35 to 74.
- **Principle 3**: no time budget. The work is bounded in its own unit (`UNION_WORK`, `MAX_TILE_COPIES`),
  and a wall-clock bound would make a raster depend on load. **`turn_path`**: the page is under ADR 7061
  by name. **The corpus walk** is not under it: the release rule is proposed and asked, Q2460.
- **The held pair, rebased** (ADR 7878): `0b5cd5024` and `7679b8109` onto `c36950895`, authorship kept, in
  a scratch clone, kept as a bundle (branch `held-rebase`) and two patches; the session worked in `~/scratch/agent/r2959/`.
  The pair's slots replace `main`'s in-flight map; ADR 7493's burst asks `get` like any caller; `main`'s
  three tests are on the pair's stall hook. The rebase: fmt 0, clippy `-D warnings --all-targets` 0,
  `raster-gpu` lib 311 passed on the RX 580.
- **Held rows by symbol** (ADR 7878's tables). `perf stat`, six children an arm: ISO p101 least / median
  ratio 1.039 / 1.057, `issue19802` 0.983 / 0.955. Callgrind, one child an arm: ISO p101 8.511 → 8.551 G,
  `issue19802` 7.244 → 7.330 G; the pipeline store −48 k in each, render and device symbols −16 k and
  −22 k, and every rise the harness's wall-scaled threads (the clock sampler's sysfs reads, their
  allocations, `warm_the_cores`). The pair adds no work to a turn.
- **Ledger**: §9.6.4 and §8.7.3.1 rows unchanged; no code changed here, no stage re-read or stamped.
- **Left**: the pair merged from the bundle once its gates run on it; the exact union's cost on marks a
  pixel or two across (4.9 M instructions a 1.4-pixel glyph), a design question; Q2460's answer.

**Gates.** `final.sh` over `-p raster-gpu -p render-cpu` (no crate changed; the crates whose costs this round read), one
run, start and end stamps equal: fmt 0, clippy 0, worker bins 0, Windows lint 0, nextest 0 (1155 passed, 2 skipped;
audit-diff 0 failed, 0 expected), rustdoc 0, programs 0, fuzz 0, launch_path 0 (6 documents, 49 figures banded, 0
outside). turn_path **101**: 36 banded, 27 judged, 2 outside on `main`'s code — the Type 3 page's step 1088.24 against
1083.90 ms (ADR 7061's row; the device at 300 MHz a third of its readings) and `personwithdog.pdf` p1 seventh 86.21
against 85.30 ms at loads 31 to 32; no band moved. conformance 100, on this record's placeholder Gates paragraph
and a scratch path named for its contents; rerun alone on the record as it stands: 0.

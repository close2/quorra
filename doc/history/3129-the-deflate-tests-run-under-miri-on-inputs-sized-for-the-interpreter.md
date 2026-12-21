# 3129 — The deflate tests run under Miri on inputs sized for the interpreter

2026-12-21, `pdf-viewer-lane3`, branch `round-3129` stacked on `round-3126` (`19820f4a0`). ADR 9230
(9231 to 9237 unused); no question. Lane 3, `doc/todo/52`'s step 4, then `doc/todo/48` step 4.

- **The ten `zlib-rs` declinations are gone** (ADR 9230). `zlib-rs` 0.6.9 is pinned and fixes the
  deallocation, so each of `filter::tests`' ten was timed alone under Miri (Stacked Borrows), one at a
  time, on this machine at a load of 40 to 90. Full size, wall time less cargo's start: `flate_round_trips`,
  `flate_falls_back_to_raw_deflate` and the stored-block cut under 5 s each, kept as they are;
  `a_deflate_stream_that_broke_is_still_corrupt` 66 s; `a_whole_stream_under_a_wrong_check_value_is_not_a_prefix`
  stopped past 10 min; the flushed stream, the raw fallback behind an armour, the bound's buffer, the chain's
  damage and every pumpable chain each stopped at the 5-minute cap. **All seven shrink** under `cfg!(miri)`
  and none declines: each keeps every window and arrangement, and its doc comment names the shape kept and
  the one given up. Wall on the final source, each including about 8 s of start: 8, 10, 11, 14, 50, 52,
  72, 38, 87 and 93 s, in that order with the chain's damage and every pumpable chain last. The note above
  `mod tests`, `ci.yml`'s comment (which also named `paint.rs` where `display_list.rs` holds the
  crossbeam-epoch declination) and `doc/verify.md` say what is; `doc/todo/52` and its README row are deleted.
- **What the interpreter charges for** was measured rather than assumed. A first guess, that Stacked
  Borrows retagged the remaining input every turn, was tested and fell: a hexadecimal pump through a
  one-byte window cost 9.4, 18.7 and 37 s of Miri's clock on 1.8, 3.6 and 7.2 KB, linear. Miri's progress
  reports, read as a sampling profile, put the bound test's time in `zlib-rs`'s `compare256`, a byte loop
  where the processor uses vector instructions. libtest's "finished in" under Miri is the interpreter's
  virtual clock (isolation), not wall time; the figures above are wall.
- **The whole job.** CI's last green `main` run (50746998902) took 22 min 7 s for `miri (pdf-syntax)`,
  its tests 20 min 20 s of wall over 1 337.9 s of Miri's clock, with the ten ignored. The ten add 173.9 s
  of that clock, about 2 min 39 s at CI's rate, so the job comes to about 24¾ min of its 30. **That is
  not "well under"**, and the healthy run had passed ADR 6061's half of the ceiling before this change.
  Here, beside the gate run at a load of 90 to 167, the whole job was stopped at 80 min with 156 of 188
  tests run, all 31 filter tests passing under Stacked Borrows. Under Tree Borrows five of the ten passed
  (the five cheapest) before a load of 188 stopped the run. Left: those five under Tree Borrows; the
  chain's damage and the raw fallback at 150 words, about 45 s of the clock; the ceiling is the owner's.
- **`doc/todo/48` step 4 not taken**: the sweep is a whole-standard extraction compared against `doc/md/`
  and every divergence read, and the Miri timing and the gate run filled the slot. 48 is unchanged.
- **Teaching**: re-read the page walk's Stage 1 whole (it rests on `filter.rs`): unchanged, stamped.

**Gates.** `final.sh` on the final source (not at `main`; the stack under it has not landed), over the 37 reverse
dependencies of `pdf-syntax`: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (12 146 of 12 146; audit-diff
failed 0, expected 0), rustdoc 0, conformance 0 without `records`, and under `--profile gates` corpus 0,
raster_golden 0 and drawn_while_read 0. No public type changed, so no fuzz stage. The two stamps are equal. Then
`records` alone, on this paragraph: exit 0.

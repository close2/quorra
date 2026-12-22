# 3183 — Whose text a show is, is asked once a string

2026-12-22, `pdf-viewer-stack`, branch `round-3183` off `land-J` (`20f03f480`, base `a7599dc94`). ADR 9591;
Q2682 unused. Two counted rows of `launch_path` held a merge of six rounds out.

- **The function**: release `launch_path` builds of main and land-J, counted by the walk's own command and
  diffed by function. `show_text` alone grew: +8 232 instructions on `xfa_filled_imm1344e` (686 glyphs, twelve
  each), +6 828 on `opt_demo`. The cause is `127fcbdf4` (ADR 9322), whose gate in `place_in_text_layer` asked
  `glyph_depth` of every code. The suspected `Saved` entries of `3b5ab5f86` moved nothing.
- **The fix**: `ShowString` holds one `TextOf` (the page's, a reversed string's, a glyph description's), taken
  once a string. The page's own case is tested first and the other two are cold. What ADR 9322 and ADR 9378
  fixed stays, and no test changed.
- **The rows**, in thousands: `xfa_filled_imm1344e` 3258.7 on main, 3266.9 on land-J, 3257.3 now;
  `opt_demo` 2912.8, 2919.6, 2911.7. No band moved.
- **Teaching walks**: eight stages re-read whole and stamped, none corrected: `how-a-page-lands-on-the-screen`
  (3), `how-text-is-selected-and-copied` (1, 2, the whole walk), `how-a-glyph-reaches-the-screen` (1, 3, 4, the
  whole walk).

**Gates.** On the final source: fmt 0, clippy 0 and rustdoc 0 (`pdf-model`), nextest over `pdf-model` and its
  dependents 100 (9 574 of 9 575 passed: the known flake `every_verb_writes_what_the_in_process_route_writes`,
  which passes alone, 0), the two FFI crates 0 (183 passed), raster_golden 0, drawn_while_read 0, corpus 0.
  **launch_path 101**: the two rows are inside at 3258.4 and 2911.6, and the three rows outside are the known
  ISO 32000-2 `open_kinstructions` 18 361.3 and `open_heap_mib` 1.583, and `opt_demo`'s script run 1474.3; no
  clock is claimed. Conformance 100 (568 of 570 passed), its two failures the stamps and this paragraph, both
  owed after the run: `teaching` rerun 0, and the `records` test then run alone, after this paragraph.

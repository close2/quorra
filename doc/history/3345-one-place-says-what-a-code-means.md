# 3345 — One place says what a code means in the archive

2026-12-26, a building round, lane 5, branch `round-3345` at `05e27d686`. Answers review 3344's C01 to C05. ADRs
[10302](../adr/10302-what-the-archive-may-say-of-a-code-is-decided-in-one-place.md),
[10303](../adr/10303-a-count-whose-first-code-is-mapped-otherwise-is-kept-beside-that-mapping.md),
[10304](../adr/10304-the-counts-a-font-needs-are-found-by-its-codes.md),
[10305](../adr/10305-accented-glyphs-find-their-bases-in-sorted-names.md).

- **C02.** Held. The map beside an encoding wrote U+FFFD over characters this reader counts on to. The count is now written there. Where
  the encoding names the code, the review's table took a loss at every target; at Level B and part 4 the font is made symbolic and loses
  nothing. The loss is left to Levels U and A.
- **C01.** Held. A code that a rewritten map leaves out is no longer named by the encoding beside it.
- **C03.** Held. A redrawn font that cannot keep a count asks for the loss `unknown-character` and says how many codes it is.
- **C04.** Held. A count whose first code the producer maps otherwise is written beside that mapping.
- **C05.** Held, and measured: one font of 16 384 ranges took 12.08 s. Each code is now looked up once.
- **One place.** `to_unicode/said.rs` says what a code means, and all six routes that write a map ask it.
- **Found on the way.** At Level B and part 4 a removed `/Encoding` took its characters with it, unsaid: `Euro` and `Lslash` read as `!`
  and `"` in the archive. A map now keeps them at every target.
- **The test that failed by chance.** 4 of 400 runs of the old code compared twice as many names, by the seed of a hash map. The names are
  sorted now, so the count is the same in every run.
- **Left.** Q2839, the owner's. No question asked.

**Gates.** One run on the final tree, 14 of 17 green first time. Exit 0: fmt, doc, clippy, bins, windows, engine, fuzz, `nextest` over 33 crates (12 252 tests, the device
ones on software Vulkan), `text_extraction`, `corpus`, `raster_golden`, `archive_corpus`, `archive_held_face_corpus`, `launch_path` (48 figures, none
outside). Three were not. `turn_path` counts `find_page_kinstructions` at 15.68 under its floor of 15.93, red on the base (Q2821), and every other
figure inside. `conformance` failed two of 602: teaching stages, all stale before this round, and
`a_run_waits_out_what_its_own_builds_left_busy`, a wall-clock bound that passed alone. The device tests again on the card: 1343 of 1344,
the one that waited 120 s for a card another account held passed alone. No band moved and no clock row run.

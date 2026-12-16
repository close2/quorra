# 2979 — A window over white space moves, and a mark past the planes is named

2026-12-16, `pdf-viewer-lane3`, branch `round-2979` on `main` `0fec29679`. ADRs 8037 and 8038 (8039 to
8044 unused); no question. Lane 3, general bottom-up work from `doc/todo/`.

- **`doc/todo/10` §3's white-space window** (ADR 8037): `FileBytes::parse_from` doubled a window the
  reader examined whole, so an offset in a run of NUL held a window the run's length. §7.2.3 reads
  "any sequence of consecutive white-space characters, not inside of a string or stream, as one
  character", so a window of nothing but white space now moves: the run's end is found a 64 KiB stride
  at a time and the reader gets the slice from the run's last byte, with that byte's offset (`read`
  takes `at`; the five readers in `xref.rs` and `document/parsing.rs` count positions from it). No
  typed outcome was owed because nothing is cut short: the value is the whole file's. Stayed in
  `file.rs` and its callers; lane 6's `parser.rs` and `repair.rs` untouched.
- **Held by** `file.rs::a_window_of_white_space_moves_past_the_run_instead_of_growing_over_it` (two
  24 MiB runs; widest slice 16 bytes, 32 MiB with the move taken out; under 5 s) and
  `tests/on_disk.rs::offsets_into_a_run_of_white_space_read_the_same_on_disk_as_in_memory` (an object
  and the table each named at the start of 8 MiB of NUL; every object, trailer and repair agree).
- **Step 2, re-derived on `main`** (a Sonnet census plus reading): `22` states nothing owed; `16` is
  third of the owner's D → B → C order and a rewrite against the oracle; `15`'s remainder is viewer
  hosts and the owner's session on the real adapter; `21`'s items each wait on a witness (a face or a
  document); `23` held a route choice into grey (a decision, not a build) and **its last section's
  residue — an image's or a shading's colourant past the sixteen spot planes reverting unnamed** —
  `pdf-model`, outside the in-flight list. Taken.
- **Built** (ADR 8038): an image (`/ColorSpace` of its own), `sh`, a shading-pattern mark and a plain
  stencil (never asked before) each name a colourant past the planes; the space is parsed again only
  where `DeviceSpots::has_colourants_without_a_plane`. Held by
  `spot_planes.rs::an_image_a_shading_and_a_stencil_past_the_planes_name_their_colourant` (fails
  `[]` with the change taken out).
- **Ledger**: §7.2.3 and §11.7.3 stay `implemented`, each with code and a test added (§7.2.3's note a
  sentence). `doc/todo/10` §3 and `doc/todo/23`'s last section rewritten as what is.
- **Stamped**, each re-read whole: page walk Stages 1 (a sentence added on the moving window) and 3;
  form Stage 6; text Stage 1 and whole walk; glyph Stages 1, 3, 4, 5 and whole walk; nothing else moved.
- **Left**: `doc/todo/10` §3's `RasterCache` census; `23`'s grey route is the owner's to choose.

**Gates.** `final.sh` (`-p` every reverse dependency of `pdf-syntax`, 37 crates; rustdoc over the three
edited; fuzz; the corpus walk, `raster_golden` and `drawn_while_read` in the `gates` profile), stamps
equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (11 708 of 11 708; audit-diff failed 0,
expected 0), rustdoc 0, fuzz 0, corpus 0 (`slow_release` not needed), raster_golden 0,
drawn_while_read 0; conformance 100, its one failure this paragraph's placeholder
(`every_record_since_the_rule_states_its_gates`). Conformance alone, rerun on this record: 0 (559 of 559).

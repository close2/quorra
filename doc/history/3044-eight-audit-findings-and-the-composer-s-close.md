# 3044 — Eight audit findings of the GPU rasteriser, the JPX writer and the processor's buffers, and the composer's close

2026-12-18, `pdf-viewer-lane5`, branch `round-3044` on `main` `85efa435c`. ADRs 8557 to 8564; no Q.
Lane 5, the second audit lane: Q094's decision half (2475-R04, R05, R06, R07, R09, R12, R13; 2476-C04), then the composer.
Each finding was re-read on `main` and held; each test below fails without its change.

- **R04** (ADR 8557): `mask_id` zeroes the encoder's `knockouts` and `element_of_knockout` around a soft mask's body walk, so a mask
  first named by a knockout group's element is the mask any other mark gets. `tests/mask_outside_knockout.rs`: 384 px differed.
- **R05** (ADR 8558): `evict_settled` asks every id it took out of the maps and returns the first refusal.
  `a_refused_release_leaves_none_of_the_others_held`: 1848 bytes stayed charged without it.
- **R06** (ADR 8559): the video conversion captures out-of-memory as well, and `within_the_device` checks a picture's side and byte
  counts against the device's limits before any resource is made. `a_picture_past_the_device_s_side_is_refused_by_name`.
- **R07** (ADR 8560): the conversion and its readback run in a `Frame` section (`InSection::framed`, `framed_mut`: additive public API
  in `raster-gpu`). `tests/video_sections.rs`.
- **R09** (ADR 8561): `copy_tile` returns `QuorraRasterError::Stitch` (new variant) for a tile that came back short or would land
  outside the raster, and the residue is summed over the tiles. `a_tile_one_row_short_is_said`; the residue has no device test, argued.
- **R12** (ADR 8562): `around` reads Lsiz and refuses a SIZ whose length is not 38 + 3·Csiz, and Csiz past 16 384 (ISO/IEC 15444-1 A.5.1).
- **R13** (ADR 8563): `a_plane_two_precincts_wide_or_tall_reads_back` pins the tag-tree sizing against the default 2^15 precincts.
- **C04** (ADR 8564): every pixmap and mask is reserved with `try_reserve_exact` (`render-cpu/src/buffer.rs`); `Allocation` names the
  bytes refused and `CpuRasterError::Misplaced` (new variant) covers the sites that are arithmetic, not memory. `buffer::tests`.
- **The composer** (ADR 8287's decision, no new ADR): `Link` holds the drawing and closing interrupts, its drop raises both, the idle
  whole page is drawn interruptibly, and the loop returns once closing. `a_close_during_a_frame_returns_without_waiting_for_it`:
  25 ms, where with the raise off it still waited at 300 s.
- **Public types**: `CpuRasterError` and `QuorraRasterError` are `non_exhaustive` and gained one variant each; every crate matching on
  them already ends in a wildcard (`viewer-device`'s `remembered`), and each is in the `-p` set below.
- **Teaching**: the page walk's Stages 5 and 6 and whole walk, and the glyph walk's Stage 5 and whole walk, rest on the edited files;
  re-read whole, true as written, stamped.
- **Ledger**: no row moved (R04's §11.6.5.1, §11.4.6 and §11.7.4.3 stay implemented; §10.7.4 departed). No owner audit file was edited.
- **Left**: Q094's 2476-C01, C02 and C03 (the CPU lane's group cost, a measuring round), and R10, R11, C05 and C06 (open in the queue).

**Gates.** `final.sh` (`-p` over the edited crates `render-raster`, `render-cpu`, `pdf-jpx-write`, `viewer-ui` and `raster-gpu` and the
direct dependents that match on the two enums or build on them), one run, its two stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0,
nextest 0 (9815 of 9815 passed, 81 skipped; audit-diff failed 0, expected 0), rustdoc 0, fuzz 0, conformance 100 (this paragraph's
placeholder); conformance alone, rerun on this record: 0.

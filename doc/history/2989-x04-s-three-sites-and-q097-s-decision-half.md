# 2989 — 2488-X04's three sites, and Q097's decision half

2026-12-16, `pdf-viewer-lane5`, branch `round-2989` on `main` `8909c61e6`. ADRs 8117 to 8123 (8124 unused); no
question. Lane 5, the second audit lane, from the back of the queue. Each finding was re-read on `main`, and all held.

- **2488-X04** (ADR 8117): `viewer-confined`'s `corpus_bytes` fails without `doc/pdf.js` unless
  `PDFVIEWER_CONFINED_WITHOUT_CORPUS` is set, and fails on a wrong name in any case. `pdf-vfs`'s F07 fails for a
  one-group process unless `PDFVIEWER_VFS_ONE_GROUP` is set. `every_warning_is_told`'s walk fails on a directory
  or file it cannot read. The first run found `a_real_pages_display_list_survives_the_round_trip` naming
  `issue7891.pdf`, which pdf.js never held, so that page had been skipped since the test was written; it names
  `issue7891_bc0.pdf` now, and the page round-trips. **Left**: `launch_path` under `PDFVIEWER_LAUNCH_XFA_READ` already prints NOT JUDGED,
  and making it exit is the gates' exit (2387-Y24), in the file lane 6 holds.
- **2482-I03** (ADR 8121): the helper program runs through a stand-in that sets `ALSA_CONFIG_PATH`. On alsa-lib's
  `null` PCM it must open and play a pass to its end; on an absent card it must refuse in its sentence.
- **I04** (ADR 8118): where either raster has a pixel that is not opaque, the index is also taken on the alpha
  plane, and each entry is the lower of the two. A black mark on a transparent raster reads under 0.2, not 1.0.
  Opaque rasters skip the second index, so their map is unchanged to the bit
  (`an_opaque_comparison_is_luminance_alone`). **No figure moved**: every gate's page raster is opaque, and
  `raster-compare`'s users' tests are in the run below. The ignored 974-page `render-raster` corpus walk was not
  run.
- **I05** (ADR 8119): `CompareError::PixelBytes` refuses `data` that is not four bytes a pixel.
  `MapIncomplete` replaces the `unwrap_or(1.0)` that read a short band as perfect similarity.
- **I07** (ADR 8120): the two headroom entry points panic on a blank `why` and on a headroom of zero.
- **2483-J06** (ADR 8122): `Engine::run_request` waits `Engine::deadline` (by default twice the wall, at least
  1 s; `with_deadline` changes it). It then abandons the realm and declines that run and every later one. The
  realm is built before the deadline starts.
- **J07** (ADR 8123): a timer's expression crosses into one slot, `TIMER_SLOT`, which the next one replaces on
  both sides; the wire is unchanged. A refused run forgets the slot's text, so a stale expression never runs by
  index.
- **Left of Q097**: the comment half, I06, I08, I09, P03, P04, P05, for a Sonnet round. **Q098**: X04's
  `launch_path` site.
- **Ledger**: no row changed, since no clause's code was touched. No owner audit file was edited. Teaching stage
  `how-a-form-field-is-filled.md` Stage 4 was re-read whole: it names neither the in-process engine nor the held
  tables, so it was stamped unchanged.

**Gates.** `final.sh` (`-p` the eight touched crates and every reverse dependency, 37 crates; `pdf-script` and
`pdf-script-worker` again with `engine`, as CI splits them, since `engine` unified into the viewers makes two of their
`assert_eq!(…, [])` ambiguous; fuzz check), stamps equal: fmt 0, clippy 0, clippy with engine 0, bins 0, Windows lint
0, nextest 0 (9564 of 9564; audit-diff failed 0, expected 0), nextest with engine 0 (297 of 297), rustdoc 0, fuzz 0;
conformance 100, its one failure this paragraph's placeholder. Conformance alone, rerun on this record: 0 (559 of 559).

# 3327 — The confined page stands and is not sent again

2026-12-25, `pdf-viewer-lane5`, `round-3327` at `ae6fde0a3`. Builds 3303-P08, 3200-P09 and 3284-C11. ADRs 10210 to 10213.

- **3303-P08, the bytes (ADR 10210).** A page that is what the worker last sent is named and not sent. The worker decides by
  the identity of its pixels or marks. The host names the answer it holds and refuses a page it does not have. A scroll over
  a still page of 3.2 MB sends under a hundred bytes. The wire is `PDFVCF39`.
- **3303-P08, the picture (ADR 10211).** In `quorra-gtk --confined` a page's last picture stands, scaled, while its draw is out, so
  a page that had a picture is never without one. A page stopped shows its old picture only where the marks are the same.
  A page that left the screen has none kept. There is no confined Qt window, and `quorra-confined` keeps its frame already.
- **3200-P09 (ADR 10212).** A printed region is given the commands near it. Ten thousand regions put 100 010 000
  commands to the rasteriser and now put 57 205. 2 408 regions of the crate's tests were drawn both ways, the same to the byte.
- **3174-H10** is not true any more: ADR 10047 draws a mask past the budget in bands.
- **3284-C11 (ADR 10213).** The fonts were shared already, and a test counts it now. The page's array of structure elements was
  copied for each annotation and is shared. 400 held files redacted both ways gave the same 400 files.
- **Found beside it.** A redaction gave the same objects other numbers from one run to the next. They are numbered in the
  document's order, and a test writes one redaction four times.
- **Teaching.** Stage 7 of how a page lands on the screen says what is named. It is not stamped: files of other rounds
  had made it stale before.
- **Question.** None. Q2826 and ADRs 10214 to 10217 are unused.

**Gates.** One run of the whole chain. Exit 0: fmt, clippy, bins, the Windows lint, the `engine` tests, the C# check, fuzz,
`corpus` and `raster_golden` (974 held, 0 moved). Exit 100: nextest, 13 907 of 14 145. The 238 are all in `render-gpu`,
`render-raster`, `quorra-draw` and `viewer-device`. The graphics card was reset during this run, under a drawing test of
`quorra-draw`, and 237 of them are refused by the marker the reset left; the other is that test. Exit 100: conformance,
600 of 602: `evidence` for review 3303, the base's, and the teaching stamps. Exit 101: doc, one link in a comment of
`viewer-confined`, mended after the run; doc, clippy and the tests of that crate then exit 0. Exit 101: `turn_path` and
`launch_path`, both refused by the marker. **Owed:** the device tests of the four crates and both counted walks, once the
marker is lifted. `records` ran alone after this paragraph, exit 0. No clock was taken.

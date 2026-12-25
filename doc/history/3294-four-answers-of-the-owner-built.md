# 3294 — Four answers of the owner, built

2026-12-24, `pdf-viewer-lane5`, `round-3294` off `d9c4ea820`. ADRs 10074 to 10077. A2715, A2757, A2689, A2768.

- **`re`'s far corner (A2757, ADR 10075).** Q2757's patch as printed. `raster_golden` moved 67 lines for it, compared by name and by layer
  with the run the question rests on: the same 67, no other. The base without the patch held all 974, so none is round 3275's, 3283's or
  another's.
- **Four styles of two clone families (A2715, ADR 10077).** Q2715's patch as printed. Two more lines moved, `issue12706.pdf` and `issue6127.pdf`,
  to the digests the question printed. Over the five documents that name such a face four pages change, looked at before and after:
  the same text in the same places.
- **It changes what a conversion says.** For `TAMReview.pdf` and `issue12706.pdf` the loss `machine-face` is no longer taken at 2b and 4: the
  window draws those fonts from the carried face, which is what was embedded. Round 3282 embeds the face the window drew, and for these
  names that is now the carried one.
- **The signed form's memory (A2689, ADR 10076).** `peak_anon_mib = none` on that row, printed as before. A test holds that the row judges its
  heap and that the other five judge both.
- **Bands for the processors a walk runs on (A2768, ADR 10074).** A set is a machine directory whose fingerprint names its processors, so
  each walk finds its own. The daily walk judges no clock until the set of its sixteen holds three days, and says so in every row.
  `tools/bands.sh retake --days` writes it. No figure is written here.
- **Tried whole.** Four walks on processors 0 to 15 without a set, on a busy machine and with no clock hold: each printed every row, judged
  none and ended as a run that judged nothing. Their logs, named as three days, were first refused for two figures the load had declined; with
  those read they gave a set of every row and key, which the four gates' tests parse. The set was then thrown away.
- **Found on the way and mended.** A retake read its rows from the first machine directory by name, which states `none` for two turns; and one
  that starts from another directory carried that machine's hand-taken split over. A second daily run of one day overwrote the first's logs.
- **Red first.** Without the patches, `22.3 0.1 4.4 0.2 re` ends at 26.699999 and not 26.7, and `TimesNewRomanPS-BoldMT` is no standard
  face. The tests of the band sets are of code that was not there.
- **Teaching.** Read whole and stamped: stage 1 of `how-a-glyph-reaches-the-screen.md`, corrected to name the clone families, and stages 1 and 2
  of `how-text-is-selected-and-copied.md`. Stages stale for the base rounds' files alone, for the train's clerk: all of
  `how-a-document-becomes-pdfa.md`, `how-a-form-field-is-filled.md` and `how-a-signature-is-verified.md`; stages 3 and 4 and the walk of
  `how-a-glyph-reaches-the-screen.md`; stages 1, 2, 3 and 7 and the walk of `how-a-page-lands-on-the-screen.md`; stages 3 and 5 and the walk
  of `how-text-is-selected-and-copied.md`.
- **Left.** The set itself: three daily runs on `main`, and the command in ADR 10074.

**Gates.** One chain on the final source, its stamp the same at both ends: fmt, clippy, bins, the Windows lint, nextest over 33 crates (11837
passed), the engine feature, rustdoc of `pdf-font` and `pdf-model`, `raster_golden` (974 held), `drawn_while_read`, `pdf-model`'s corpus, the
oracle, `pdf-archive`'s corpus, `archive_corpus`, and the counted rows of `turn_path` and `launch_path` all exit 0. Conformance exits
100, one test of 602 red: the teaching stages named above as the clerk's. No clock was judged and no figure of a band moved but the one A2689 takes away.
The `records` test, run alone after this paragraph was written, exits 0.

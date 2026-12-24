# 3281 — The last resort, named at every row it answers

2026-12-24, `pdf-viewer-stack`, `land-T` at `df4232afa`. ADR 10017. Two documents held train T.

- **The cause, run.** `363_Risk-Based Management of Groundwater Contamination _Paper.pdf` and `Ghent_PDF-Output-Suite-V50_ReadMeFirst.pdf`
  each hold a page whose `DeviceCMYK` marks are blended under overprint mode 1. The `/DefaultCMYK` for the rest of the file is
  written only beside that page's picture, and it answers the rows on inks, palettes and transparency groups by the same
  decision, so each takes the picture's losses. `state-every-loss` named the picture at the `DeviceCMYK` row alone (ADR 9869).
- **The class.** That profile was silent at 41 rows a picture answers; each now names `picture:page`, with a line on what the source did.
- **One more, found by asking the same question of the rest.** The row for a `/DescendantFonts` naming no `CIDFont` is answered by the
  font row's decision and fails without it. `state-every-loss` refused such a file; it now ends in the picture there too.
- **The other profiles.** `at-least-a-scan` names the step at every such row. `as-shown` never kept a page's text as a picture, and the
  fixture it refuses now it refuses with the old reach too. The other six profiles keep no picture.
- **A test for the class.** For each shipped profile and target: if it pictures a page's content anywhere, it may be silent at no row the step is
  built at. The rows come from the converter's own list. A `stop` counts as an answer.
- **An operator's older file** is told of the six colour rows as of the others.
- **Red first.** The test of the class, the three colour fixtures and the font's were red with the profile as it was; the operator's was red
  with the six rows left out of what is told.
- **Pictures taken.** The Ghent file: page 4 of it, its text and 16 leaves of its structure tree. The groundwater paper: page 1, its title page. Both
  at 2b and 4, and both for the `DeviceCMYK` row. A third file, `issue3928.pdf`: both its pages at 2b, for an
  integer past the limit (`implementation-limits/integer-values`).
- **Against `main`** (`archive_corpus`, train S's log). No document is newly refused at any profile and target it sweeps. Beside what train T
  already gained, `issue3928.pdf` is gained under `state-every-loss` at 2b.
- **Left to round 3274.** 30 rows of `state-every-loss` that name steps and do not end in the picture, and two that say `stop`
  (`separations-of-one-name-agree`, `no-external-stream-data`).

**Gates.** On the final source: fmt 0; clippy 0; nextest over `pdf-archive-convert`, `pdf-archive` and `quorra-transform` 0 (2338
passed); conformance without this record's paragraph 597 run, 596 passed, the one being `records`, which exits 0 alone with it; two
teaching stages re-read and stamped. Both archive walks (`archive_corpus`, the validator's `corpus`) exit 0, the validator's report equal to `main`'s.

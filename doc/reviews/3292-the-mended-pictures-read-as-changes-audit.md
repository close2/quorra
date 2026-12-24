# Review 3292 — The mended pictures, read as changes

2026-12-24. A read-only audit of round 3291's draft (`8ab893bb3` on `7978efbbe`; ADRs 10058, 10059, 10061 to 10064), which mends
review 3290. It was worked in the worktree `pdf-viewer-audit3292`. Nothing was built or run: the findings rest on the code read, and
each names the test a fix round writes first.

Findings: [findings.json](3292-the-mended-pictures-read-as-changes-audit/findings.json). **0 high, 4 medium, 3 low.**

| id | severity | what | group |
|---|---|---|---|
| 3292-C01 | medium | Stray characters under the picture of a page whose group is DeviceCMYK | G1 |
| 3292-C02 | medium | Replaced sections times glyphs, with no bound | G2 |
| 3292-C03 | medium | A replacement over a vertical run is laid as large as the run | G2 |
| 3292-C04 | medium | A drawn initial is joined to its word only as the first text of a page | G2 |
| 3292-C05 | low | Text of a refused or hidden drawing is said to be clipped away | G2 |
| 3292-C06 | low | A check box without /AS: the state in the picture is said to be in none | G3 |
| 3292-C07 | low | Past 64 MiB an embedded PDF is converted again, and the last pass has least | G4 |

## The two that matter most

**3292-C01.** The ledger the draft extends is handed to every run of a page, and a page composited in DeviceCMYK is run twice. The
other lists of the ledger say the same thing twice and are none the worse. The new one, the replaced sections, holds places in a text
whose provisional spaces are taken back at the end of each run. The first run's earliest entry outlives the second run and is moved
twice. What lies there by then is laid under the picture as if the file had stated it. This is the one place found where a list
that runs beside another is not taken back.

**3292-C04.** The test for a drawn letter has nothing before the letter. A book has a heading or a paragraph there, and then the
letter is laid by the line above it or not at all.

## Whether three tests are red on the base

Read, not run; round 3293 is to show it.

- **C02** (`kept_tests.rs`): it cannot compile on the base, whose store has another interface. With the fix taken out of the new store,
  that is without the number of bytes kept beside each picture, the test of 600 pages is red, since it asks for no further drawing.
- **C09**: `a_page_is_drawn_again_only_where…` tests the store alone and stays green if `convert` hands each pass a store of its own.
  What holds the wiring is the bound of ten drawings in `tests/archive/redrawn.rs`. That is red with a store for each pass; on
  the base it does not compile, for want of `Conversion::drawings`.
- **C12** (`only_the_same_file_has_asked_before`): it uses only what the base has, and is red there in the case of the changed file.

## What was attacked and held

- **The ordinary page.** Without a ledger nothing in the drawing, the text, the selection or the reports differs, and the page pays one
  test of an `Option` for each string shown. The records of a section are opened and closed in pairs, past the bound on nesting too.
- **Lists beside lists within one run.** Soft masks and groups run a second time rewind the ledger; a Type 3 description adds nothing to the
  text layer; an imported page takes the ledger off.
- **What a picture lacks.** Hidden text, text of size nought and an uncovered space owe no mark. A cut `CMap` is still named.
- **A stale picture.** The key holds the page, the annotations by place, the redrawn fonts shown and the resolution. A font is
  redrawn one way and under one number for all trials, a direct one included. An output converted again and an embedded file have
  stores of their own.
- **The store.** What the present step asks for is never given up, the bytes add up, the resolution does not depend on what was asked
  before, and the search ends after at most nine tries.
- **The cut of a long replacement** falls between characters, so no surrogate pair is halved.
- **The count of an embedded file** is not multiplied by nesting: the inner conversion draws no documents of its own.
- **A changed file.** A second worker that ends before the file is open leaves the answer as it was, and the way back from an embedded
  document rests on its container being the same.

## Doubts not filed

- A font selected through an `ExtGState`'s `/Font` is not among the fonts a page shows, so a redrawn one is not in the picture's key. A
  redrawn font is written from the outlines the window drew, so no difference in the picture was found.
- `count_stand_ins` counts codes shown in modes that paint nothing. A `/CharProcs` that holds no stream for a name is passed over
  without a word, as it was before.
- An annotation that stays loses its rollover and down appearances, and the sentence about it says it keeps all but the one shown.
  Whether another row of the report names them was not settled; the text of ISO 19005 is not held in the tree.
- The statement page counts the states emptied and not the characters left out; the report and the history have both.

## What was read, and what was not

Read whole: `content/ledger.rs`, `text/show.rs`, `text/readback.rs`, `run/marked_ops.rs`; `photographed/kept.rs`, `pictures.rs`,
`pieces.rs`, `text_layer.rs` with `kept_tests.rs` and `pieces_tests.rs`; `decisions.rs`, `settle.rs`, `fenced/staying.rs`; the six ADRs,
the draft's notes and review 3290. The whole diffs of the other files of `pdf-model/src`, and of `fenced.rs`, `fonts.rs`, `report.rs`,
`report/records.rs`, `rewrite.rs`, `statement/fonts.rs`, `redrawn.rs`, `lib.rs`, `prepare.rs`, `kept_edits.rs`,
`drawn_attachments.rs`, `redrawn.rs` and `attachments_as_pages.rs` of the tests.

In part: `content.rs` 640–1459 and 2385–2640, `marked.rs` 120–739, `group_runs.rs` 40–240, `soft_mask.rs` 380–560, `press.rs` 60–175,
`photographed.rs` 1–1519 and what follows only around the history's sentences, `derived.rs` 1–330, `redrawn.rs` 395–600 and 860–935,
`lib.rs` around the passes, `kept_edits.rs` 1355–1470, `the_picture_is_always_had.rs` (its diff, the vertical test's end not).

Not read: the rest of those files, `to_unicode.rs` (the draft leaves it as it was), `pictures_tests.rs`, the fuzz targets, the
conformance ledger's changed rows beyond a glance, and `doc/state-of-play.md`. 3290-C05 and C06 are round 3282's and were left.

## Fix groups

No two share a source file.

1. **G1, one ledger for each run** (C01): `content.rs`, `content/ledger.rs`. Round 3282 works on the count of codes beside it.
2. **G2, the pieces under the picture** (C02, C03, C04, C05): `photographed/pieces.rs`, `pieces_tests.rs`, `photographed.rs`,
   `the_picture_is_always_had.rs`. C05 needs one field from `marked_ops.rs`, after G1. Round 3282 has `photographed.rs` open.
3. **G3, the state that is shown** (C06): `fenced/staying.rs`.
4. **G4, the count of the embedded** (C07): `decisions.rs`, or the sentence of a new ADR.

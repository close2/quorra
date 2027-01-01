# 3553 — GTK's ordinary window over a worker

2027-01-01, `pdf-viewer-lane3`, branch `round-3553` from 4f8135757.

- **What the confined side left out is answered** (GTK's part): the attached files, a search matched otherwise, comments, signatures, printing, the edits kept and put back. Where the worker cannot know, the seat says so.
- **`quorra-gtk --confined` opens the ordinary window** ([ADR 11640](../adr/11640-the-ordinary-window-over-a-worker-and-the-word-for-the-former-one.md)). The former window stands under `--former-confined-window`. This machine's fonts are lent, `--no-machine-fonts` turns that off, and a missing worker is an error that is said.
- **The window hears later** ([ADR 11641](../adr/11641-a-window-hears-its-viewer-later.md)), **and what was last said stands until then** ([ADR 11642](../adr/11642-what-was-last-said-stands-until-the-next-answer.md)).
- **The drive found what the suite over workers could not**, since the suite waits for each answer: controls taken down while a person typed, a file archived from nothing, an empty list of earlier states, a transition from the wrong place, a note's box that did not come, a menu of the page over a link, a file without what was marked that was made and never said to be. Each is mended, most with a test that does not wait (`late_answers_tests.rs`).

**The drive**, 186 steps of `quorra-gtk` on each side:

| | This process | Workers |
|---|---|---|
| works | 134 | 129 |
| wrong on both sides | 8 | 8 |
| wrong with workers only | | 5 |
| not offered here, or to be looked at | 44 | 44 |

Two of the 129 are the black-out steps, which were wrong in the whole run and passed in a run of their own after the last mend. The five: a page whose marks weigh more than its pixels is drawn by the worker and crosses as a picture, so it has no stand-in while it is zoomed, no picture kept of it and no part drawn first (`82-zoom-stand-in`, `82-retained-page`, `82-zoomed-window`); a link that asks for a window of its own replaces the document, which the window says (`100-presentation-switched`); and `errand-as-it-was-mouse` clicks into a tooltip, where the same clicks into the dialogue open the state.

Wrong on both sides, so not from the workers, and not looked into here: `20-tab-order-and-save`, `46-script-alert`, `47-script-response`, `68-script-pointer`, `73-list-arrows`, `74-combo-arrows`, `66-signature-policy`, `66-signature-policy-altered`.

**Photographs.** Of 169 of the same name, 105 are the same in every pixel. Of the other 64 eleven pairs were looked at side by side: a cursor, a path, a moment of a page on its way, and a line above the page that comes later and so lies over it. One of them showed a page number left behind, which is mended. The other 53 were not looked at; most differ in less than a tenth of the picture.

**`launch_path`**, a fresh run of the base against this tree: 41 counted figures, all within 0.13 %, all in their bands. The clocks were run on a busy machine and judge nothing.

**What the window's process does**, thousands of instructions, this process and then over a worker: an open to page one 20579 and 3370; a move 61 and 126; a letter in a small form 233 and 139; a scroll 93 and 117; a turn 305 and 118. One round trip each.

Left: the last words of `Seat` that only Qt, `quorra` and the C interface ask; the former window, which round 8 of this stage takes away.

**The teaching walks**, re-read whole against the files and stamped: the page's Stage 7 and its whole walk; the form field's Stages 2, 4 and 6 and its whole walk; the text's Stages 3, 4 and 5 and its whole walk; the signature's Stages 3 and 5. Corrected: the page's 7, the form field's 2 and 6, the text's 3 and 5, which now say that GTK's window may read through a worker and waits for what it says. Not stamped, since only other rounds' files moved under them: the page's Stage 3, the form field's Stages 1 and 3, and the whole walk about PDF/A.

**Gates.** On 55d115cbc: `cargo fmt --check`, the workers' build, the check for Windows and the fuzz targets' check each ended 0, and over the eleven crates of the windows so did clippy and `cargo doc` with warnings as errors; their suites, 4493 passed, 0 failed, 12 skipped. After it only a comment, documents and one test of `viewer-confined` changed: its suite, 276 passed, 1 skipped. Conformance without `records`: 609 of 610; the one red is the stamp test, over the stages named above that other rounds' files moved. `confined_wire` was fuzzed for 241 seconds, 391022 runs, with no finding. An earlier run had stopped the target itself: it compared the number each picture is given, which two readings of one answer do not share. The target leaves that number out, the bytes read clean, and they are kept as a test (`an_answer_read_twice_is_two_pictures_alike`). The GTK suite with its documents in workers, 326 of 326, before the last code commit and not again after it. Not run here: the walks, `raster_golden`, `turn_path`.

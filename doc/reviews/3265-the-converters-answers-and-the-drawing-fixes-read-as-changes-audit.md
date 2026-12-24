# Review 3265 — The converter's answers and the drawing fixes, read as changes

2026-12-24. A read-only audit of two changes in train T: round 3246's answer to review 3262 (`38f94611f` to `08a4739ef`), and the
drawing half of round 3256 (`3d0e67bb3`, ADRs 9877 to 9884, 9685, 9691, 9728, 9888, 9897). It was worked in the worktree
`pdf-viewer-audit3265`. Nothing was built or run; each finding names the test a fix round writes first.

Findings: [findings.json](3265-the-converters-answers-and-the-drawing-fixes-read-as-changes-audit/findings.json). **1 high, 2 medium,
0 low.**

| id | severity | what | round | group |
|---|---|---|---|---|
| 3265-C01 | high | A page's frame and its place on the screen are rounded differently, so a toolkit window blurs a finished page at some zooms | 3256 | G1 |
| 3265-C02 | medium | On the device, a radial blend between circles that touch from inside turns into a few bands | older; its lines were changed by 3256 | G2 |
| 3265-C03 | medium | A page becomes a picture for marks the picture does not hold | 3246 | G3 |

## The one that holds the train

**3265-C01.** ADR 9877 stops a page from gaining a pixel by the rounding of its scale. The change is in the function that sizes a frame.
The viewer has a second copy of that arithmetic, which says where the page is on the screen, and its comment says the two must agree to
the pixel. The copy was not changed. A page of 595 by 842 units, zoomed out once from full size, now has a frame 476 pixels wide in a
place 477 wide. The GTK and Qt windows read that as an old frame waiting for a new one: they stretch it by a pixel, which blurs it, and
keep saying a frame is on its way. Before the change both were 477. The test that holds the two together tries one page size, for which
they still agree.

## Whether C01 to C06 of review 3262 hold

They do, for the shapes tried, but for the way into C01 that 3265-C03 describes. A page left with no row is passed over; the loss is asked
of the sites that keep a picture; the blended page is pictured beside others; pictures are given back in both branches, and the output is
checked against the target again, so a wrong give-back cannot leave a claim that is false. The bound of 67 108 864 comparisons is said
where the marks would have gone onto an appended page. On the way to a picture it is not said, which ADR 9871 states.

## What was tried and not filed

- The cost of the patch fineness of ADR 9685 on a mesh of many patches: a shading holds at most 16 384 patches, which bounds it.
- The opacity canvas of ADR 9897: a tiled stroke with both a line and a dot is refused as a brush before it is written, so none is lost.
- A form's `/BBox` and `/Matrix` read by place (ADR 9883), the silence in front of a damaged clip (ADR 9888) and the spaces at a broken
  line's end (ADR 9728) were followed to their callers, and nothing was found.
- The soft mask's reach, the object composited once under a mask, wide images, the strips' clips and the closing join hold in all three
  backends as read, turned and mirrored matrices included.
- What review 3249 lists as left, Q2757 and the entries still not read by place are not filed again.

## Fix groups, in order

| group | findings | files |
|---|---|---|
| G1 | C01 | `pdf-render/src/{backend,lib}.rs`, `viewer-core/src/open.rs`, `viewer-core/src/open/magnification.rs`, `print-job/src/gdi.rs`, a test in `viewer-host/src/stand_in.rs` |
| G2 | C02 | `raster/crates/raster-gpu/src/shaders/shading.wgsl`, `render-raster/tests/headless_quorra.rs` |
| G3 | C03 | `pdf-archive-convert/src/fenced.rs`, `pdf-archive-convert/tests/archive/marks_kept_as_shown.rs` |

No two share a file. C01's change in `raster_extent` alone is one line and can land before the rest of G1.

## What was read, and what was not

Read whole: the converter's diff, and the diffs of `pdf-render`, `render-cpu`, `render-gpu`, `render-raster`, `raster`, `pdf-colour`,
`pdf-model`, `print-job`, `pdf-media-worker` and `pdf-archive-convert`; ADRs 9877 to 9884 and 9897; review 3249; the record of 3256.
The functions around the hunks were read whole in the converter's `fenced.rs` and `lib.rs`, in the stroke, closing, outline and radial
code, and in the device's shading shader.

Read in part: the patch code, `stand_in.rs`, the XPS writer, the forms' text layout and the page tree's edit (ADR 9917).

Not read: ADRs 9885 to 9887, the mechanical changes to tests and the pictures behind the fifteen moved golden lines. The XFA
scripts and forms in `pdf-model` were only looked over; round 3266 reads them. No subagent was used.

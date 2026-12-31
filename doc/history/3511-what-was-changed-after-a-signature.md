# 3511 — What was changed after a signature, found without a window

2026-12-30, `pdf-viewer-lane3`, branch `round-3511`, on `bc1214e0d`.

- **Tests take their files away** ([ADR 11396](../adr/11396-a-tests-directory-goes-when-the-test-ends.md)), also when they fail. The helpers of the windows, the C interface, the printing programs, the locks and the bands use the one in
  `tools/conformance/test-support/scratch_dir.rs`. `crates/viewer-gtk/src/confined/tests/annotating.rs` is left: another round works in it.
- **Part one of finding what was changed after a signature** ([ADR 11394](../adr/11394-the-comparison-of-two-versions-is-a-crate-above-the-interpreter.md), [ADR 11395](../adr/11395-a-mark-is-the-same-where-the-same-shape-lands-with-the-same-paint.md)):
  the crate `pdf-difference`. It follows the changed objects to their pages, compares marks and words there, says what no page shows, and does it for every signature that holds.
- **The trial's documents are made by our own generator**, forty and two more, each with what was done to it. `cargo run -p pdf-difference --example changed_documents -- <directory>` writes them.
- **The fuzz target `what_changed`**, with those documents as its seeds.
- **Not here**: the drawn pictures with their threshold (part two), and the locked worker with its time and memory (part three). Nothing calls the crate yet.

**Gates.** Tests of `pdf-difference`, `pdf-signature`, `print-windows`, `pdf-syntax`, `viewer-host`, `viewer-ffi`, `viewer-ui`, `viewer-gtk`, `viewer-qt` and `render-raster` under Xvfb: 4465 run, 4465 passed, 25 skipped, and the temporary directory they were given
was empty after them. Formatting, clippy with every target and warnings as errors, rustdoc and the Windows lint: exit 0. The fuzz target ran a minute, 466 runs, no crash. Counted `launch_path`: 47 of 49 figures hold; the two outside are the first frames of
question Q2949, both below their bands and as they were in round 3502. Conformance: 609 of 609 without `records`, which ran after this paragraph. Five stages of the teaching walks were read again and stamped. Not run: every other walk.

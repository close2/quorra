# 3373 — A hostile file does not reach past the sandbox, by its length or its words

2026-12-26, `pdf-viewer-lane3`, `round-3373` at `5171e55dc`. ADRs 10410 to 10416. Mends `3208-B10`, `3208-B14`, `3174-H12`, `3174-H15`, `3174-H19`,
`3174-H20`, `3174-H21`.

- **B10.** Every host prints a document's words through one escape with a bound: the transform's in-process route, both mounts, the print program,
  `quorra-draw`, and the notes, media sentences, drops, saves and trace lines of the windows. ADR 10413 names the places left in round 3360's files.
- **B14.** ADR 10414 lists the answers of every worker with the bound of each. Mended: the lists, inventories, warnings, joined text and notes of a mount;
  the outputs, bytes and lines of a transform; the lines and outputs the archive panel holds.
- **H20.** A mesh's sides are joined by direction and distance, and past a count of tries the shading is a region. Elements are compared in a sweep.
- **H21.** A long character map is format 12, with its true length.
- **H15.** Circles that touch from inside are a region, not a brush whose origin is on its edge.
- **H12, H19.** What is said of a cell's headers is bounded, and a line's languages are read once.
- **The daily run** can be handed a clock, and its test no longer reads the machine's.
- **Not mended.** A string many structure elements share is copied for each (`pdf-model`, `viewer-core`, held by round 3366).
- **Question.** None. Q2869 is unused.

**Gates.** One run on the final tree, over the crates and everything that depends on them. Zero: the workers' build, and Clippy for Windows over this
round's crates. Not zero, and each the base's: formatting (1), Clippy (101), Clippy for Windows (101), documentation (101) and conformance (100, three
tests), in files of `pdf-signature`, `pdf-model`, `pdf-syntax`, `viewer-core`, `viewer-ffi`, `viewer-qt` and one of `pdf-transform` this round did not touch.
Two more were this round's, a Clippy lint in a test and a link in a comment, and both are mended since: Clippy and the documentation of those
two crates then gave 0. The tests: 6464 run, 2 failed. One is the base's, a count of `Pages::new` in `writing.rs`. The other, the GTK window's
`the_last_picture_stands_until_the_size_wanted_last_is_drawn`, ran out of its 120 s on a machine with a load near 100, and passed alone in 1.4 s.
Of the walks, the 23 that this round's own files owe: 22 gave 0, `raster_examples` at its second start, because the first named no worktree.
`turn_path` gave 101 for `find_page_kinstructions` alone (15.65, Q2821). The other walks the list names are owed for the base or for one line of
`Cargo.lock`, and were not run. No clock was read. The `records` test, run alone after this paragraph, gives 100 for four records of the base (3351, 3352, 3355, 3358) and none for this one.

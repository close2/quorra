# 3544 — A worker for each document, and another when it dies

2027-01-01, `pdf-viewer-lane3`, branch `round-3544` from round 3542's 914f4d8b6.

- **One worker a document** ([ADR 11593](../adr/11593-a-document-has-a-worker-of-its-own.md)), started when the document is opened and ended with it. Which command is for whom, and which document is in front, is decided in the window's process. A document that hangs or dies holds back no other.
- **Another worker when one dies** ([ADR 11572](../adr/11572-a-dead-workers-document-is-opened-in-another.md)): the document is opened again, the edits since the last save are made once more, the person is where they were, and what cannot be made again is said by name. A question that ends two workers is given up, and the document stands. `kept_edits` moved from `viewer-host` to `viewer-seat` for it.
- **Reading ahead and printing** ([ADR 11595](../adr/11595-a-page-ahead-and-a-page-for-paper-through-the-seat.md)). Two pages for paper of each document of the pair test are the same on both sides, in what they are made from and in every pixel.
- **The machine's fonts** ([ADR 11596](../adr/11596-the-seat-lends-a-worker-the-machines-fonts.md)): off until a window says so.
- **The stop rule has not been met** ([ADR 11598](../adr/11598-what-a-gesture-costs-the-window-across-the-boundary.md)): a move, a key, a scroll and a turn are one round trip each, the caret's new place and what *Undo* would do included. A key and a turn cost the window's process less than now, a move and a scroll some thirty to sixty-five thousand instructions more.
- **Three answers more** ([ADR 11597](../adr/11597-what-a-viewer-answers-by-a-method-goes-down-behind-a-command.md)): what *Undo* and *Redo* would do, whether the document allows an operation, and which pages have something marked for removal.

No window holds the confined side and no program has an option for it.

Left: the seat's methods that still answer with nothing there, which are those whose confined arm is `Self::Confined(_)` in `documents.rs`, `done.rs` and `said.rs` of `viewer-seat`; the attached files; a search matched otherwise; and what a page's PostScript functions report while it is drawn for paper.

Teaching walks. Read again whole: the page walk's stage 7, the form field walk's stages 1 and 2, and the whole-walk section of those two and of the text walk. The page walk's stage 7 says what this round added.

**`launch_path`**, a fresh run of the base against this tree: 41 counted figures. Instructions within 0.06 %, a hundred more at each open; KiB read, calls to read and the live heap of an open the same; the live heap with page one between 2.57 % less and 0.12 % more. All in their bands. The clocks were not run.

**`confined_path`**, the base and this tree: what the base has outside its bands (the bytes of one more restriction, and three documents' memory) is outside here too. This round puts two rows over by a hair, the host's work for a turn back in the ISO standard (21.53 against an edge of 21.5 thousand instructions) and for the first frame of `opt_demo` (534.83 against 534.6): an answer that came early is kept with the kind of frame that asked for it. The bands were not moved.

**Gates.** `cargo nextest run` of `viewer-seat`, `viewer-confined`, `confined-transport`, `viewer-core`, `viewer-host`, `viewer-ui`, `viewer-gtk`, `viewer-qt`, `viewer-ffi`, `viewer-accessibility` and `viewer-device` under a virtual display: 4452 passed, 2 failed, 12 skipped. After the last change to `viewer-confined` and `confined-transport` the same without `viewer-core`: 3178 passed, the same 2 failed. The two are `an_issuer_that_has_answered_is_not_asked_again` and `an_answer_that_is_kept_is_used_and_said_with_its_day`, which fail since the first of January 2027 and pass with the clock ten hours back: their signer's key has 2048 bits, and the program says of such a key from this year on that it is not held to be safe. `cargo clippy --workspace --all-targets -D warnings`, the formatting, the documentation of the crates touched, private items with it, and the Windows lint without a finding; the conformance suite 613 of 613 with this record in the tree. Not run: a walk, `raster_golden`, `turn_path`, and the new tests on Windows and macOS, where they do not compile in.

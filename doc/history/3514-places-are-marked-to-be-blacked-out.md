# 3514 — Places are marked to be blacked out

2026-12-30, `pdf-viewer-lane5`, `round-3514`. The first of two parts of point 1 of ADR 10954: marking, and seeing what will go. Taking the words out of a file from the window is the second.

- ***Black Out…*** in the Edit heading, the command search, the bar beside marked words and the right-click menu. Words by dragging over them, a place by dragging beside them or with Ctrl, both by keyboard too; a red frame, and the colour
  that will stand there under the pointer ([ADR 11410](../adr/11410-a-mark-shows-what-will-go-and-takes-nothing-out.md)).
- **A line stands above the page while a place is marked**, says that nothing is removed yet, and holds *Discard the Marks* and *Take Them Out…*, which is pale with its reason. A save and a close ask first
  ([ADR 11411](../adr/11411-while-there-are-marks-a-line-says-that-nothing-is-removed.md)).
- **Every place of a word** is a number first and one step to undo after ([ADR 11412](../adr/11412-every-place-of-a-word-is-a-number-before-it-is-a-mark.md)).
- **The list of comments** shows the marks as marks, with a `kind:` of their own ([ADR 11413](../adr/11413-a-black-out-mark-stands-in-the-list-and-is-no-comment.md)).
- **After the find line is closed the page has the keyboard** in the GTK and Qt windows. It had gone to nobody.
- **Two errands** in `tools/drive-windows.sh`, by mouse and by key: every place of a word marked.
- **Not here**: the removal; the confined windows, where the row is pale with its reason; the Windows window's own bar and menus.

**Gates.** `cargo nextest` over `pdf-model`, `viewer-core`, `-host`, `-ui`, `-gtk`, `-qt`, `-ffi`, `-confined`, `-accessibility` and `pdf-archive-convert`: 10138 passed. Clippy, rustdoc, `cargo fmt` and the Windows lint: exit 0.
Errands of three windows: 77 work, 21 not offered, one missed (`errand-find-key`, GTK). `corpus`, `raster_golden` and `drawn_while_read` in the `gates` profile: exit 0. `launch_path`: exit 101, on the two rows of
`doc/questions/Q2949` alone, both under their bands. `turn_path`: exit 0. Conformance without its records: 609 passed.

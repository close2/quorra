# 3505 — Words are marked, noted and answered where one reads

2026-12-30, `pdf-viewer-lane5`, `round-3505` on `join-6`. The first round of ADR 10829: its points 1 to 3, in the Qt, GTK and own-drawn windows.

- **A bar beside marked words** with *Highlight*, *Underline*, *Wavy Underline*, *Strike Out*, *Note* and *Copy*. It covers no marked word, takes no keyboard and goes with the pointer. After *Select All* the
  tab key goes into it. `u`, `j` and `n` are new keys ([ADR 11355](../adr/11355-a-bar-comes-beside-marked-words-and-goes-by-itself.md)).
- **A note and its box.** A note is put down with a click, or beside marked words, and written at once. The box says who, when and what, holds the answers and has *Reply*, *Done*, *Change* and *Close*. It
  stands for the document's popup in these three windows, whose letter-by-letter editors are gone ([ADR 11354](../adr/11354-a-note-is-read-written-and-answered-in-one-box-beside-it.md)).
- **States in a reader's words**, a submenu *Mark As*, and a name that is asked for once ([ADR 11356](../adr/11356-a-comment-s-state-is-said-in-a-reader-s-words.md)).
- **Enter on the comment the tab key found** opens it. Before, no key did but by way of the menu.
- **The Qt window's page has the keyboard from the start.** Before, the first Tab went to the window's own rows until the page was clicked.
- **The core's answer about a comment** carries what it answers and the state it sets, so the confined greeting is `PDFVCF48`.
- **Two errands** more in `tools/drive-windows.sh`, each by mouse and by key.
- **The errands found that no button of the GTK bar and box answered the mouse**: the box claimed the press before its buttons had it. Each errand has a state directory of its own now, so that the change
  one leaves behind does not come back as a line above the next one's page.
- **Not here**: points 4 to 6 of ADR 10829, the list of ADR 10832, a box in the confined windows, and the Windows window's half, which needs calls the C interface has not.

**Gates.** The six window crates: 2569 of 2570 passed, the one was a list of submenus in Qt's window check that lacked *Mark As*; mended, `viewer-qt` 154 passed. `pdf-model` and `pdf-archive-convert` 6198 passed.
`corpus`, `raster_golden` and `drawn_while_read` exit 0. Clippy, rustdoc, the Windows lint and `repair_census` exit 0; `cargo check --workspace --all-targets` exit 0. The errands of the three windows: 66 work, 0 wrong,
21 have no command yet. Counted `turn_path` exit 0. Counted `launch_path` exit 101 on the two rows of `doc/questions/Q2949`, both below their band, and nothing else. Conformance: 612 tests, exit 0 after three mends.

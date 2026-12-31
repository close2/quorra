# 3509 — Every comment in one list that reads along

2026-12-30, `pdf-viewer-lane5`, `round-3509`, finished as round 3510. Points 1 to 5 and 7 of ADR 10832, in the Qt, GTK and own-drawn windows.

- **A panel *Comments***, a row for each comment under its page: colour, who, when, what it says, the marked words, the answers and the states. It is read page by page beside the reading, the page in view first
  ([ADR 11378](../adr/11378-every-comment-stands-in-one-list-that-reads-along.md)).
- **One line to search in**, and a switch that draws what it leaves out pale on the page ([ADR 11379](../adr/11379-a-search-of-the-comments-leaves-the-others-pale.md)).
- **Answer, tick off, change, delete in the row**; several at once, with a colour, as one step to undo ([ADR 11380](../adr/11380-several-comments-are-done-with-in-one-step.md)).
- **The Qt list never finished filling with five thousand pages** as a list view, which measures every row after every change. It is a tree view of one level now.
- **A stale room for the acts** made the last row of the own window's list grow with each handful of pages. A test holds it.
- **The own window's panel is wider**, since seven names stand over it, each with the room its word needs.
- **The confined greeting is `PDFVCF49`**, for the edit of several comments, the going to one and the pale drawing.
- **`viewer-ffi` keeps its six panels** as a list of its own; the menu's row *Comments* is dimmed there with its reason.
- **One errand** more in `tools/drive-windows.sh`, by mouse and by key: all comments gone through and ticked off.
- **Not here**: the list in the confined windows and in the Windows window, point 6 of ADR 10832 and points 4 to 6 of ADR 10829.

**Gates.** `cargo nextest` over `viewer-core`, `-host`, `-ui`, `-gtk`, `-qt`, `-ffi`, `-confined` and `-accessibility`: 3919 passed; the four window crates again on the last text: 2022 passed;
`pdf-model` and `pdf-archive-convert`: 6198 passed. Clippy, rustdoc, `cargo check --workspace --all-targets` and the Windows lint: exit 0. Errands of three windows: 71 work, 21 not offered, one missed
(`errand-find-key`, GTK); GTK again: 24 work, none missed. `launch_path`: exit 101, on the two rows of `doc/questions/Q2949` alone, both under their bands. `turn_path`: exit 0. `corpus`, `raster_golden`
and `drawn_while_read` in the `gates` profile: exit 0. Conformance: 612 passed. `page_one_s_marks_are_drawn_on_the_graphics_device`
timed out twice at 120 s on the shared card, waiting for it, and passes on the software device.

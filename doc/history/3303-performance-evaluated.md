# 3303 — Performance, evaluated

2026-12-25, `pdf-viewer-audit3303`, `round-3303` at `a08f73cf5`. An evaluation asked for by the owner on 2026-12-24; no code changed.

- **Subject.** What costs time after the first page, in every window: faults, and what would make the program faster still.
- **Result.** [Review 3303](../reviews/3303-performance-evaluated.md), `3303-P01` to `P20`: 4 high, 7 medium, 9 low. Eight rest on a
  count this round took, twelve on the code read, and each says which.
- **The first to fix.** P01: a keystroke in a field rereads every page on the screen on the answering thread, 22.0 M instructions
  a key on the corpus's tax form where opening it and reading the page is 39.5 M.
- **The toolkit windows.** P02: after every event the GTK and Qt windows copy every visible page into a new picture.
- **The owner's example.** P03: a scroll step is a whole frame made from nothing. A frame moved by whole pixels is the frame drawn
  there (0 of 1 446 400 pixels differ on a text page, 20 to 32 by one level elsewhere), and half a window more costs 1.38 frames.
- **The scroll that stops.** P04: no frame and no movement while an uncovered page is read; the read ahead never runs during a scroll.
- **Counted beside those.** P05 a pointer move, 0.65 to 1.58 M instructions; P06 a named colour space parsed at every `cs`,
  285 000 instructions each; P10 a field hit test, 0.74 M; P12 a 2 pt hatch on A4 cut at 65 481 cells; P16 a Type 3 glyph, 33 000.
- **Kept.** One frame in flight, the bounded caches, the launch path's deferrals, the layout that does not grow with pages.
- **Question.** Q2806: may the page a scroll is moving toward be read before the scroll reaches it?
- **For the quiet run.** Five scripts in the `clocks` directory of the session's own scratch, about 26 minutes after one build; no clock was taken here.
- **Not covered.** Windows and macOS hosts, XFA layout, the script and media workers, the converter beyond its passes, a window
  driven by hand.
- Fourteen fix groups, each with the files it owns.

**Gates.** None ran: the round changed no code. `cargo nextest run -p conformance --test records --test questions` ran alone on
the written files and passed. What else ran were measurements on a `gates`-profile build of this commit: `callgrind_interpret` and `wheel_cost` from the tree, and two prototypes
of the round's own that are not delivered, each under `perf stat -e instructions:u`. No gate ran (0 of 0).

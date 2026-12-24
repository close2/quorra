# 3267 — A page's side is rounded in one place

2026-12-24, `pdf-viewer-lane3`, `round-3267` off `5072dd58a`. The three findings of
[review 3265](../reviews/3265-the-converters-answers-and-the-drawing-fixes-read-as-changes-audit.md), each with its failing test first.

- **C01, which held train T.** `pdf_render::whole_pixels` is the one rounding of a page's side to pixels, and frames, places in a
  window, fits, GDI sheets and the bound on a photographed page ask it (ADR 9945). Red before: at 20 % a page of 595 by 842 had a frame 119 wide in a
  place of 120, and a Letter sheet at 96 dpi was 817 by 1057.
- **C03.** A page is kept as a picture only for marks the picture holds, counted by annotation, and the report says why a picture left the
  others out, the bound on comparisons included (ADR 9946). The test found one more: marks went into a page whose balanced content already
  nests 28 states, and the output was then refused for 29. They take the next step now.
- **C02.** The device's radial blend takes the stable form of the quadratic (ADR 9947). The test's second pair of circles found the same clause
  wrong on the processor too: circles that touch as written, whose rounding leaves them a little apart, were filled whole in the ending
  colour. Both lanes now ask whether they touch by the size of that rounding.
- **`print_system_options`.** Green as it stands. With the `setPageRanges` line taken out and a word for a page list, it ends with exit
  status 10 and Qt's words: "word does not follow the correct syntax. Please use ',' to separate ranges and pages, …".

**Gates.** fmt, clippy, bins, Windows lint, nextest (14 676 passed), GPU suites (1114 passed), rustdoc, fuzz check: all 0. conformance
100: 593 of 594, the one red being teaching stages that files of train T's earlier rounds made stale; the one this change alone made stale is
re-read and stamped. Walks: raster_golden 0 (974 held, 0 moved), drawn_while_read 0, `pdf-archive` corpus 0, archive_corpus 0, turn_path 0
and launch_path 0 (counted rows, none outside its band). The `pdf-model` corpus walk was 101 at a load of 230 to 300, held by eight slow
entries alone; run once more by itself at a load of 48 it was 0 in 10 s. records alone 0.

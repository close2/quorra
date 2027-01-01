# 3552 — The page told on Windows, and a clip judged by its file

2027-01-01, `pdf-viewer-lane7`, `round-3552` on `e105f5779`. ADRs 11633 to 11636; 11637 and 11638 are unused.

- **2325-Y02** (ADRs 11633, 11634, 11635). The Windows window gave a screen reader its page as nothing. What is told is the tree the other
  windows publish, laid out once as a list in `viewer_accessibility::told`, handed over by nine calls of the C interface, and answered to UI
  Automation by a peer for each element: pages with their text, headings with a level, links that are followed, tables with their headers,
  fields that answer through their control. Nothing is read before an assistive program asks.
- **Three runs on Windows taught three things** that nothing on this machine shows. The projection of WinRT refuses a collection
  expression for a list that cannot be changed. XAML's peer of a text box hands out no Value pattern. And the steps that were there before
  find the page's own field first, which is how the second was noticed in seven places.
- **2339-U01 and 2339-U02** (ADR 11636). A clip was judged by the type written beside it. Its file is asked now: the format of a WAVE file,
  the sample entry of an MP4 file, and whether an H.264 picture is a field. What this program does not decode is not called playable, so the
  next rendition or the machine's own player has its turn, and no sentence promises a hand-over that does not happen.
- **Not done.** Words cannot be marked through UI Automation. Nobody has listened to the page with Narrator or NVDA; the steps of
  `tools/check-winui-window.ps1` ask what such a program asks.

**Gates.** The window on Windows: every step of `tools/check-winui-window.ps1` works, 851 lines and none wrong, in the run of `860a85063`; of that
run the whole test job had not ended when this was written. Here: fmt, clippy with warnings as errors and rustdoc exit 0 over the crates touched,
the workspace checks, the Windows lint exits 0, and `tools/dotnet-check.sh` has no warning. The tests of `pdf-model`, `pdf-media-worker`,
`viewer-host`, `viewer-accessibility` and `viewer-ffi`: 6097 passed. The C program drives the interface, 10 of 10. Conformance: 613 of 613, this
record's own gate run after it was written. The pixel walks and the clocks were not run: no line the interpreter draws with was changed.

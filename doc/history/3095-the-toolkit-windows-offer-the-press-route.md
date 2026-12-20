# 3095 — The toolkit windows offer the press's route where the queue takes PDF in colour

2026-12-20, `pdf-viewer-lane3`, branch `round-3095` on `main` `efdbe3c4f`. ADR 8958 (8959 to 8965
unused); no question. Lane 3, `doc/todo/76` row 9's first item.

- **The choice** (`viewer_host::print_route`, ADR 8958): `Route::ask` asks the CUPS queue a dialogue
  chose, at `ipp://localhost:631/printers/<name>`, what it takes; `Route::of` takes the press's route
  only where `Accepts::press_cmyk` holds, and every other answer keeps the toolkit's RGB path with a
  sentence naming the queue and the reason. `NativeWindow::print` takes the `PrintGrant` itself in
  place of its fidelity (GTK, Qt, `viewer-ffi`); Qt's `showing_what_would_print` keeps its fidelity
  argument because the owner's `print_defaults_spec_audit.rs` calls it so.
- **GTK**: a box on the paper tab, the queue asked on a thread at each `update-custom-widget`,
  sensitive and checked only while the answer is the press's, the tab's scaling insensitive while it
  is checked; `begin-print` holds the losses, then stops GTK before its first page and the job runs
  once `run` returns. The confined GTK window offers no route (its viewer is behind the pipe).
- **Qt**: the same box on the Page tab, checked by default since Qt says nothing as its printer
  changes; after the hold the queue is asked, and a qualifying job runs under a `QProgressDialog`.
- **Shared**: `SpoolingJob` is the spool's one per-page step, taken by `spool_granted` and by
  `PressJob`, whose thread converts, compresses and submits; `PressPrint` draws a page at a time as
  `PrintingPage` does, and a page that does not draw stops the job with nothing sent (ADR 8269's
  rule). `JobTemplate` carries `copies` and `sides`; the current page, a selection, even or odd
  alone, n-up, a scale and uncollated copies send the job the toolkit's way, by name.
- **Tests, no printer**: routes from stated and loopback answers, the encoded queue address, a job
  sent and its `job-id`, stopped and empty jobs sending nothing, a window's job stopped on a page not
  given, the template on the wire, GTK's settings carried and refused.
- **Not taken**: the winit print panel (row 9's next item), which needs CUPS-Get-Printers and a card
  in `viewer-ui`'s chrome — more than the round had left after item 1's gates.
- **Docs**: row 9 and todo 76's status rewritten; todo 80 marked done. Ledger §14.11.5 stays
  `implemented`, citing `print_route.rs` and two of its tests. **Teaching**: the form-field walk's
  stages 2 and 6, the text walk's 3 and 5 and the signature walk's 5 re-read whole after
  `native_window.rs`, GTK's `host.rs` and Qt's `window.cpp` changed; none describes printing and
  every name stands, so nothing changed; all five stamped.

**Gates.** `final.sh` on the final source over `viewer-host` and its 7 reverse dependencies: fmt 0,
clippy 0, bins 0, Windows lint 101 (the shared sccache server reset a connection compiling
`zerofrom`, os error 104), nextest 0 (1 613 of 1 613; audit-diff failed 0, expected 0), rustdoc 0,
conformance 0 without `records` (562 of 562), fuzz 0; the two stamps are equal. The Windows lint
rerun alone on the same source: 0. No hardware test is reached but `launch_path`'s walk, which the
brief does not name. Then `records` alone, on this paragraph: exit 0.

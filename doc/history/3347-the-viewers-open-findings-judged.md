# 3347 — The viewer's open findings, judged on the code of the day

2026-12-26, `pdf-viewer-lane4`, on `d9338dbd7`. The 57 findings of reviews 3298, 3308, 3312, 3318, 3320, 3323 and 3329 that the queue still
called open. ADRs 10318 to 10320.

- **The queue was behind the code.** Rounds 3315, 3324 and 3333 had mended nearly all of them, and each has a test that says so. Six
  of the findings named the scroll's margin, which 3324 took out. The list, a line for each, went to the orchestrator.
- **One was open in half**, 3318-C03: a click on a box of the page took two undos, and the first left the box on with its action taken
  back. The value, the press and the release are now one step in the core, so for every host that sends them (ADR 10319).
- **Five harms had their mend in one window and stood in another**, always `quorra-confined`, whose worker answers after the next key is down.
  `q` typed behind a click in a field closed the window with the work unsaved. A letter typed after a page turn became the field's whole
  value. A click on a check box ran its action and left the box off, which ADR 1987 had said it did not. A close said nothing of a change the
  worker had not answered, in the confined GTK window too. Escape over an idle worker ended it with every change. ADRs 10318 to 10320.
- **What the first run showed.** Three of the new tests used an action that hides a field and expected an undo to show it again. Hiding is the
  view's and no undo touches it, so the tests now use a form reset. An older test typed into a field that nothing had clicked, and now clicks it.
- **Seen red.** Each part was taken out again and its test failed: eight tests in one build, five in a second, and all 175 of the focused run
  passed with everything back.

**Gates.** One chain, on the finished tree, over the ten packages that are `viewer-core` or depend on it, on the graphics card. Exit 0: fmt,
doc, clippy, bins, the Windows lint, nextest (3 395 of 3 395), `engine`, the .NET check, the fuzz check, `fixed_documents` (73 documents), `corpus`
and `launch_path` (48 figures, no clock). Exit 100: conformance, 600 of 602, on `repair_census` for two sites of `found_pages.rs` and on teaching stages;
the two stages stale by this round's files alone were read again and stamped. Exit 101, each as on the base: `turn_path`, on
`find_page_kinstructions` 15.63 (Q2821); `accessibility_census`, on `issue15716.pdf`; `selection_census`, on four documents. Not run:
`raster_golden` and `text_extraction`, since no crate they read was touched.

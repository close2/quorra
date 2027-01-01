# 3540 — A test that fails now and then, and small faults of the windows

2026-12-31, `pdf-viewer-lane4`, `round-3540`, on round 3537 joined with 3538 and the eighth train. Five items, in the brief's order.

- **The now-and-then test asked too early.** `a_damaged_file_says_so_in_a_row_that_was_kept_for_it` hid the line and scrolled while the report on the file was still being made beside the window. The row is kept until then, because
  the report may still bring a line; the next move gives it back, so no person is left with an empty row. The test waits for the report now, as two beside it do, and `a_row_is_kept_while_the_report_is_made_and_goes_with_the_next_scroll` holds the state at will.
- **What a person asks of the view while a document opens is done when it is there**, in `quorra` and in the native windows, as the confined window did already ([ADR 11574](../adr/11574-a-page-turned-before-the-document-is-there-is-turned.md)).
- **The *Convert to an Archive File* card** of `quorra` wraps its sentences, is no wider than the window, and scrolls its profiles round the chosen one where the window is too low. Looked at in four sizes: 800 × 1000, 320 × 480, and with twice the scale 800 × 1000 and 1600 × 700.
- **`quorra-confined`** says on itself why it is empty ([ADR 11575](../adr/11575-a-confined-window-that-stopped-says-why-on-itself.md)): there was a window, and it was grey. A word beginning with `--` that it does not know is no file name there; `quorra` had that already.
- **A plan gives up as soon as it knows** ([ADR 11576](../adr/11576-a-plan-that-gives-up-as-soon-as-it-knows.md)): 30.82 G instructions to 13.57 G for 24 MB in which nothing is painted, 14.21 G to 11.43 G where text comes first.

Seven stages of the teaching walks were read whole; three were given a sentence, one of them the divided read of a long stream, which the walk had denied.

Not done: a share shown while a stream is inflated and planned. A stream whose only cut stands at its end is still planned for nothing. A card that leaves out profiles for want of room does not say how many.

**Gates.** `cargo fmt`, clippy over `pdf-model` and the five window crates with `-D warnings`, the workers' build, rustdoc and the Windows lint: exit 0. `cargo nextest` over the six crates: 6856 run, 6856 passed. `corpus`,
`raster_golden` and `drawn_while_read` in the gates profile: exit 0, their five ignored walks over the tracked corpus not run. `launch_path`: exit 0, its counted rows inside their bands. Conformance without its records: 610 run, 609 passed, the
other one teaching stage that rests on the interpreter's folder; it was read whole, corrected and stamped, and conformance whole after that, with its records: 613 run, 613 passed. No other walk and no drive was run.

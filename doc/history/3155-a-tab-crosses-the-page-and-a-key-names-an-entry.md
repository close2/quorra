# 3155 — Tab crosses the page, and a structure key names an entry

2026-12-21, `pdf-viewer-lane5`, branch `round-3155` on `main` `81b06b9bf`. ADRs 9439, 9440, 9441
(9442 to 9446 unused); no question. Lane 5, audit. Reviews 2375's F11 to F14, 2370's T09, T10, T12
and T13, and 2372's R04 and R06, each re-checked first. All ten were still open on `main`.

- **F11 fixed.** `pdf_model::tab_order::takes_focus` leaves a popup out of the walk unless the view
  shows it open (Table 186's `/Open`, default false). The note's own stop is what opens it.
- **F12 fixed by a choice (ADR 9440).** §12.5.1 is silent past a page. Tab past a page's last stop
  turns to the next page that has one, raising `/Bl`, `/PC`, `/PO`, `/Fo` in that order. Shift-tab
  goes back. The walk wraps within the page only where no other page has a stop.
- **F14 fixed.** `ViewState::set_field` refuses `Off` and a clear for a radio set with Table 229's
  `NoToggleToOff`, whichever host sends them.
- **T09 half fixed (ADR 9439).** An element written inside its parent's `/K` is counted apart from
  the elements that reach no page, and is reported by its form. Carrying it stays open.
- **T12 fixed.** `support::check_structure` also checks a form's `/StructParents`, that each
  parent-tree array member names an element holding that MCID in that stream, each OBJR's `/Obj`,
  and each `/Headers` string against `/IDTree`. Every existing caller passes.
- **T13 fixed.** A page key is carried only where the source tree has its entry; the rest are
  written with none and counted.
- **R04 fixed.** The GTK operation is built in `the_operation`, which sets `use-full-page`, so
  §12.5.6.22's target media is the sheet, as in the Qt host.
- **R06 fixed (ADR 9441).** `viewer_host::PrintDefaults` drops a count below 1 and carries a larger one
  as stated: a cap would turn the winit panel's said refusal into a silent 999. It drops reversed
  ranges, and `within` holds the rest to the page count. GTK applies it.
- **Left open.** F13 needs a typed-text buffer for obscured fields in `viewer-ui`, which is a host
  redesign. T10's code is now `pdf-archive-convert/src/tagged.rs`, which lane 4's stacked rounds
  are changing.
- Every new test failed on the old code, except R04's and R06's, which call functions the old code
  did not have.

**Gates.** `final.sh` ran twice. The first run's nextest exited 100 on `viewer-host`'s
`the_job_is_the_document_s_print_preferences`: ADR 9441's first form held `/NumCopies` to 999, which
made the winit panel's said refusal unreachable; the cap is gone and ADR 9441 says why. The second
run, on the final source, has matching stamps (`81b06b9bf` + `09eb21c8e8272e56`). fmt 0; clippy
`-D warnings --all-targets` over the 32 crates 0; worker bins 0; Windows lint 0; nextest `--lib --bins
--tests` 0 (9742 run, 9742 passed, 87 skipped); rustdoc `-D warnings --document-private-items` 0;
conformance without `records` 0; `fuzz` `cargo check --bins` 0; pdf-model `corpus` 0; `raster_golden`
0; `drawn_while_read` 0; `audit-diff` 0 (failed 0, expected 0). `records` ran alone after this
paragraph was written.

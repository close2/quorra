# 3153 — A mark wound both ways is measured as its set, and a hidden form is cut

2026-12-21, `pdf-viewer-lane6`, branch `round-3153` off `main` (`81b06b9bf`). ADR 9096 accepted;
ADRs 9423, 9424 (9425 to 9430 unused). Lane 6, audit queue: A2612, Q068 X09, Q069 D14 D17.

- **2373-P02, landed on A2612** (ADR 9096, accepted). Round 3112's held change applied as it was:
  `area::wound_both_ways` in `render-cpu`, consulted by `area::fill`, and the planted test
  `overlapping_portions::bands_wound_against_one_another_in_one_pixel_are_both_painted`. Nothing on
  `main` had moved under the patch; the ADR's status line alone changed. `raster_golden` regenerated
  on the owner's word: held 965, moved 9, unheld 0 — exactly the nine first pages A2612 names
  (`ZapfDingbats.pdf`, `bug1175962.pdf`, `bug1815476.pdf`, `bug1820909.1.pdf`, `bug1865341.pdf`,
  `bug2014080.pdf`, `bug911034.pdf`, `issue19971.pdf`, `issue3405r.pdf`), each "raster only".
- **Perf**: `turn_path` states no instruction-counted row (its `commands` is the list's) and never
  calls `render-cpu`; `launch_path`'s counted rows end at the render request. None can move or was retaken.
- **2318-X09, fixed**. Two fuzz targets: `xfa_resource` writes the input's NUL-separated packets as
  §K.2's array (template, datasets, config, localeSet), reads `Resource::read`, runs the save, submit
  and print validations and `Datasets::keep` with one change per field by SOM name, and holds that a
  splice parses again; `xfa_picture` formats a picture under a `localeSet` the input states, twice,
  one answer inside a five-second ceiling. Seeded; 20 000 inputs each from the seeds, no crash.
- **2324-D14, fixed** (ADR 9423). `ViewState::enter_hidden_forms`, a host setting the redaction sets:
  a form §8.11 hides is entered hidden rather than skipped, its codes placed as a hidden section's
  are, so the walk's count holds. Tests `a_form_on_a_layer_that_is_off_is_cut_rather_than_refused`
  and `a_form_invoked_inside_a_hidden_section_is_cut_rather_than_refused`, both refused on `main`.
- **2324-D17, fixed** (ADR 9424). A code shown in a clipping mode (`Tr` 4 to 7) meeting the region
  refuses the page by name: §9.3.6's clip changes, and with every glyph gone "no clipping shall
  occur". Tests `text_in_a_clipping_mode_under_the_region_refuses_the_page` and its mode 0 control.
- **Ledger**: §10.7.4 gains the planted test, §12.5.6.23 the D14 and D17 tests; statuses unchanged.
  Queue: P02, X09, D14, D17 FIXED r3153; `expected-failures-current.json` empty, and stays so.
- **Teaching**, re-read whole and stamped: page walk stages 3 (`entered_hidden`) and 5 (ADR 9096),
  text walk stage 1 (a hidden form entered for a redaction), corrected; form walk 3 and 5 hold.

**Gates.** `final.sh` on the final source over `render-cpu`, `pdf-model`, `pdf-transform` and their
reverse dependencies (35 packages), stamps equal at start and end: fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 100 (10 329 of 10 330; audit-diff failed 1, expected 0), rustdoc 0, conformance 0
without `records`, pdf-model's gates walks 0 (`raster_golden` held 974, moved 0; corpus and
`drawn_while_read` ok), fuzz check 0. The one failure, `quorra-transform::confined
every_verb_writes_what_the_in_process_route_writes`, is a clock: its two routes' `archive` outputs
differ only in the XMP history's `stEvt:when`, one second apart, and the `/ID` that follows from it;
alone it passes, exit 0; a test comparing two runs that write the time is left as a defect. Then
`records` alone, on this paragraph.

# 2868 — A screen reader reads what optional content shows, and a page area's `occur` its own defaults

Lane 3, in `pdf-viewer-lane3` (`main` at `37bd836e1`). A clause round on two subjects: what round 2865 left
(ADR 7125 point 5: does a screen reader's text leave out a switched-off layer?) and finding 2318-X04.

**The reading.** A permission, not a requirement. §8.11.3.1 binds drawing and lets an interactive processor "choose
whether to use the document's current state of optional content groups" for its other features. §14.8.2.4's `shall`
defines tagged *content* as every graphics object, visible or not. That is met: hidden codes are still read back,
placed and inside the structure's ranges (ADR 5557). Its NOTE leaves speaking invisible text a choice. §14.9.1–§14.9.6
are silent on hidden content, and §14.9.4 asks for "what a person would see". ADR 7149 takes the current state.

**The surfaces.** `select::lines_for` skips a code that `reachable` refuses, so neither an untagged page's `DrawnText`
nor an element's caret lines stand on one. `device_lines` writes the space between shown glyphs from the readback less
`Hidden`'s bytes. `accessibility::spoken` speaks each span less its hidden bytes and rebases §14.9's substitutions with
`Hidden::shown_before`: a `/Alt` wholly inside the section is dropped, one enclosing it is spoken once. Mode 3 is still
spoken, and `SetGroup` on brings the text back. Hosts (`viewer-accessibility`, GTK, Qt, the C ABI) follow unchanged.

**X04.** `Occur::read` takes the container's class. A `pageArea` or `pageSet` defaults to `min` 0 and no `max` (page
786; page 298 for no `occur`), and a stated `min` still fills an absent `max`. `dynamic()` reads only a subform's
`occur` (page 333, "at the level of individual subforms"; page 263 makes a page container's limits layout's). ADR 7150.
No layout or Form DOM changes: the merge copies a page container once, and the static layout reads no `occur`. Only
the classification moves: a template whose sole varying `occur` is a page container's is now static, so its save,
submission tests, scripts and redaction proceed. **2318-X04 closed**: page 786's defaults by class, and page 333's
test limited to subforms (`template::a_page_areas_occur_takes_page_786s_defaults`, `..._does_not_make_a_form_dynamic`).

**Tests.** `select::a_screen_reader_s_lines_leave_a_hidden_section_out`;
`headless::a_screen_reader_reads_nothing_of_a_layer_that_is_off_and_all_of_it_once_it_is_on` (untagged lines, a tagged
`P`'s name and lines, an inner `/Alt`, mode 3, `SetGroup`). **Ledger.** 8.11.3.1, 14.8.2.4, K.2 stay `implemented`; tests and notes take ADRs 7149 and 7150. Teaching:
the selection walk's stage 3 corrected; its whole walk, stages 4 and 5 and the form walk's stage 1 re-read; all stamped.

**Gates.** `final.sh` over the two crates and their 31 reverse dependencies, one stamp: fmt, clippy, bins, windows,
nextest (9150 of 9150), doc, fuzz, `pdf-model` corpus, raster_golden, drawn_while_read 0 (the last three because
`xfa-form` sits under `pdf-model`); conformance 100: this paragraph's placeholder, and two XFA blockquotes in
`template.rs` that its quotation gate reads as unattributed ISO text. Those became inline quotes; rerun on that
comment-only change: fmt, clippy (`xfa-form`, `pdf-model`), `xfa-form` nextest (119 of 119), doc 0. `audit-diff`
failed 0, expected 0. Rerun on this record: conformance 0.

**Left, in order.** A structure element whose every content item is hidden still stands in the tree, named by its `/T`
or `/Alt` (ADR 7149's cost). 2318-X12 (page 338's example under ADR 3917's subform reading).

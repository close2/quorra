# 2892 — A script that restates a removed field's value, and two page-walk sentences

Lane 6, in `pdf-viewer-lane6` (`main` at `650596118`). An audit round on queue Q027 (reviews 2324 and 2321).

**D10** (ADR 7341). Held: the XFA redaction read only the bound data value, the `form` value and the template default.
`traces::survivors` read every carried script, but only for the page's removed text, so a field's value was never
searched for. Now the `/V` and `/DV` text strings of each removed widget's field join the runs, and a copy elsewhere is a
`Warning`. `pdf_model::xfa::redacted` reads every `script`, `caption` and `assist` of the template and `form` packets for
each removed value: the text it empties, plus `/V` and `/DV`. One that spells a value answers `Unclearable::Restated`,
and `/XFA` goes whole with the script, said as a `Departure`. `items` is not read: it is the options list, as `/Opt` is
(D03). `traces::restating_scripts` walks the catalog's closure, skipping removed annotations, and reads every `/JS`
(string or stream). One that spells a value refuses the redaction by path, before anything is written, never quoting it.
Matching is word-bounded and case-blind on the literal; ADR 7341 records the cost. Tests:
`redaction_leaves_no_trace::an_xfa_script_that_restates_the_value_goes_with_the_resource` (the finding's
`this.rawValue` in an initialize event), `…::an_acroform_script_that_restates_the_value_refuses_the_redaction` (another
field's `/AA /C`), and three in `xfa::redaction::tests` (script, caption, a longer word that is not the value). D10 closed.

**W09.** The finding's own premise had aged: since ADR 4910 all four codecs go through `pdf_sandbox::decode` (`dct.rs`,
`jpx.rs`, `jbig2.rs`, `ccitt.rs`). Stage 1 item 4 now says `filter.rs` answers `None` for them, that they are stage 3's
image pipeline, that each has a file, that they are confined by default, and that `Isolation::InProcess` decodes them in
place. The diagram's edge is dashed and labelled. `pdf-model/src/image.rs`'s module comment still said DCT ran in
process "until Q1614" and left out CCITT; it is rewritten to the one route. W09 closed.
**W10.** Stage 7 item 4 now names `device_lane`, `draw_on_the_device` and `PageLane` (ADR 2070). It says where the lane
hands a page back to `CpuRasterizer` (a refusal, a faster processor prediction under ADR 1831, no device) and that
`--cpu` holds no lane. W10 closed.

**Teaching.** Re-read whole and stamped: the page walk's stages 1 and 7, and the selection walk's stage 1 (it depends
on `redact.rs`; its one claim, one text-layer entry per code, stands unchanged).

**Ledger.** 12.5.6.23 stays `departed`: "two refusals" becomes three, with the script refusal and the two tests added.
K.2 stays `implemented`. No owner audit file was edited.

**Gates.** `final.sh` over `pdf-model`'s 32 reverse dependencies (`pdf-transform` among them), one stamp at both ends:
fmt, clippy, bins, windows, nextest (9104 of 9104), doc, fuzz, `pdf-model`'s corpus, raster_golden and drawn_while_read
exited 0. conformance exited 100: this placeholder, and the repair census on `ranges_text`'s default, now marked
`// not a repair:`, one comment line. Rerun on the final source and this record: fmt 0, conformance 0. `audit-diff`: failed 0, expected 0.

**Left, in order.** Q027's W13 and W14 (the form walk; another lane re-stamps it now). Q026's L04 after round 2890 merges.

# 3148 — Audit Q068's and Q069's lows are answered, from the front

2026-12-21, `pdf-viewer-lane6`, branch `round-3148` on `main` `f26be544b`. ADRs 9383 to 9386 (9387
to 9390 unused); no question. Lane 6, audit.

- **X14** (`xfa-form`, ADR 9383): page 385 spells `scriptTest`'s middle level `warn` and page 881
  `warning`; `template::level` reads both for all three tests, and an unlisted level is noted as
  `AttributeUnusable` and read as the default.
- **X08** (`xfa-form`, ADR 9384), in part: the XML reader hands the application XML 1.0 §2.11's
  line feeds and §3.3.3's attribute spaces; the ranges stay the file's, `&#xD;` stays a carriage
  return. **Left**: page 137's mixed-content value, which needs the children's interleave positions.
- **X11** (`pdf-model`): `Stated::resource`'s sentence rewritten; `/XFA` is read by one `entry`, the
  array's packets by one `named_packet`, the stream's template by one `stream_template`, at the six
  sites that copied the match (redaction's `other_packets` among them).
- **D13** (`pdf-transform`, ADR 9385): a restated element's `/A` loses §14.8.5.7's `/Summary` and
  §14.8.5.6's `/Desc`, by the owners those clauses allow, written back direct.
- **D12** (`pdf-transform`, ADR 9386): a removed `FileAttachment`, `Sound`, `Movie`, `Screen` or
  `RichMedia` annotation's payload the output still writes is named in a warning.
- Every new test failed on the previous code, checked by reverting the fix alone.
- **Left open**: X10 (the save is `view/writing.rs`, held by round 3147; the array form needs a new
  packet object), X09 (fuzz targets), D14, D17 (budget), Y13 (a field on `AccessibilityNode`
  crosses the confined wire and every host).
- `xfa_page_one_census` before and after the reader change: equal, and empty — the lane reaches
  no corpus document that states `/NeedsRendering`, so it says nothing either way.
- Teaching: the text walk's stage 1 (it rests on `redact.rs`) re-read whole; it stood; stamped.
- Ledger rows touched (§14.8.5.6, §14.8.5.7, §12.5.6.23, §K.2, §12.5.6.15, §13.7.2) stay as they
  were; none was `unreviewed`.

**Gates.** `final.sh` on the final source over the 3 crates changed and their reverse dependencies,
33 in all: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10 225 of 10 225; audit-diff failed
0, expected 0), rustdoc 0, conformance 0 without `records`, fuzz 0, and with `pdf-model` changed,
its `corpus`, `raster_golden` and `drawn_while_read` under `--profile gates` 0 each; the two stamps
are equal. An earlier run failed clippy and the Windows lint on `traces.rs` (a doc word unticked,
`restate` past 100 lines) and was rerun whole after the fix. Then `records` alone, on this
paragraph: exit 0.

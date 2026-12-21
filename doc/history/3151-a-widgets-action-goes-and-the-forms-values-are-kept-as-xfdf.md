# 3151 — A widget's action goes and the form's values are kept as XFDF

2026-12-21, `pdf-viewer-lane4`, `round-3151` off `round-3149` (22a2af832). ADR 9407 (9408 to 9414 unused).

- **The held text decides the shape.** The XFDF 3.0 text under `doc/md/` (A97) has a `value` element for a field
  and no element for an action on a widget or a field. It lists `Widget` as unsupported, says FDF's `JavaScript`
  has no XFDF equivalent, gives `field` only child fields or values, and allows `Action` only under a `link`
  annotation's `OnActivation`. So ISO 19005-4 section 6.4.1's *values or logic* is carried as the values. Writing a
  `URI` as a `link` would describe an annotation the producer never wrote; ADR 9407 argues that line.
- **Built.** `as = "xfdf"` is read (`config.rs`, `PRESERVABLE_AS_XFDF`). `xfdf.rs` writes each `/T` as a `field`,
  nested as `/Kids` nests, with each terminal's `/V` (inherited by Table 226) and `/RV`, escaped by the held text's
  conventions; signature fields write no value. `attach.rs` takes a per-file relationship: `form-data.xfdf`, `FormData`.
  The decision is `Configured` with the discard's rewrite and a sentence stating the loss (`PRESERVED_AS_XFDF`).
- **Test first.** `a_widgets_action_goes_and_the_forms_values_are_kept_as_xfdf_at_four_f` failed with the `as` key
  ignored, as on the base (`Unauthorised`, not `Configured`), and passes, the output conforming at 4f. Also new:
  `xfdf.rs`'s escape unit tests and `profiles.rs`'s `the_profiles_xfdf_answer_at_four_f_is_carried_out`.
- **Witnesses** (`quorra-transform archive --in-process --to 4f --profile no-data-loss`, release binaries in
  separate directories): the lane's release binary from before this round refused all 30 that round 3149 named
  (exit 4: the site unbuilt, and Annex A.2's no-embedded-file refusal). This source converts 21 (exit 0); veraPDF calls four of them 4f-compliant
  (`annotation_hidden_noview`, `js-buttons`, `bug1669099`, `listbox_actions`). Four have this site answered but are
  refused on another row: `160F-2019` (section 6.6.3), `issue15096` and `resetform` (section 6.6.1),
  `isartor-6-9-t02-fail-a` (a Type 1 program). Five are refused because the source states no `/ModDate`, which
  Table 45 requires and the profile's `on-failure = "stop"` keeps: `opt_demo` and four veraPDF files.
- **A2608** (the owner, added mid-round). `keep-everything` answers `annotations/appearance-dictionary-holds-only-normal`
  with `stop` at 4f and 4e as at the other four targets; the mitigation entry says so, and nothing is built.
  Test: `keep_everything_stops_on_the_rollover_and_down_appearances_at_every_target`. For `--remedy-sites`, the
  row no longer appears among `keep-everything`'s unbuilt answers at 4f and 4e. The widget-action row no longer
  appears for the three 4f profiles. `doc/todo/66` now names the transfer-function `preserve`s as next.
- Code: `pdf-archive-convert`'s `xfdf.rs` (new), `config.rs`, `attach.rs`, `lib.rs`, `prepare/annotations_and_attachments.rs`,
  its tests. Docs: `doc/pdf-a-mitigations.md`, `doc/todo/66`, `doc/profiles/keep-everything.toml`. Ledger: §12.7.4.1,
  §12.7.4.3, §14.13.2, §7.11.3 already `implemented`, none moved. Audit files: none. Teaching: the PDF/A walk's
  Stages 1 to 5 and The whole walk re-read whole; Stages 2, 3 and 5 gained the XFDF file and ADR 9407; all stamped.
- Left, in order: the transfer function's `preserve` at 4f and 4e, which needs a file format for a function
  object; the XFDF file's logic half, only if ISO 19444-1 is bought and gives fields an action element (A97).

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies on `round-3149` (stacked, not
brought to main), both stamps `ade18eafb360a83e`: fmt, clippy, bins, windows 0; nextest 0 (3 829 of 3 829, 45
skipped); audit-diff 0 (failed 0, expected 0); doc, conformance (records left out), fuzz, gates bins 0; the
validator's corpus 0 and archive_corpus 0, this row's lines as round 3149's (the walk converts `no-data-loss` at 4,
not 4f). Then `records` alone, after this paragraph: 0.

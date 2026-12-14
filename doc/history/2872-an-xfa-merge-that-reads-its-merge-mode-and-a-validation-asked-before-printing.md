# 2872 — An XFA merge that reads its merge mode, and a validation asked before printing

Lane 6 (audit), in `pdf-viewer-lane6`, branch `round-2872` from `main` at `9d779462d`. The rest of audit queue Q025:
review 2318's X05 and X13, each checked open on this base before it was fixed.

**X05 (ADR 7181).** The merge read neither the root subform's `mergeMode` nor the config packet. `MergeMode::read`
reads the attribute from the root subform alone (page 991). `FormDom::merge` takes `MergeOptions` and refuses any value
other than `consumeData` by name (`MergeError::MergeMode`), rather than binding it by `consumeData`'s rules.
`matchTemplate` was read against the walk: direct matches only (page 175) and a data node made where none matches
(page 185) fit it. Re-binding across parents (page 200) is stated for fields, and Example 4.63 extends it to subforms
under one parent, so building it would be an inference. Relational reach needs the unread data description. So it
is refused, not declined: the mode changes every binding of the form. `Config::unfollowed`'s rules (record, start node,
range, transforms) are recorded in `FormDom::declined` under `config`. `Declined::reason` is now a `String`.
The finding's part (c) does not hold: page 531 makes the first data group the one record by default. Tests: four in
`xfa-form`'s `merge::tests`, and `pdf-model`'s `xfa::tests::a_root_subform_stating_match_template_is_refused_by_name`
and `a_config_that_nominates_records_is_declined`, each over both of the resource's forms.

**X13 (ADR 7182).** `Config::validates_on_print` reads page 1340's `prePrint`. A print runs `Occasion::Print`'s null,
datatype and format tests after the `prePrint` scripts, and the activation runs the script tests. `begin_printing`
reports each message and asserts the new `Restriction::PrintInvalid` against `Operation::Print` where one fails at
`error`, so the reader's level decides. `preExecute` is not read: this program sends no web-service request.
Tests: one in `config::tests`, three in `xfa::validate::tests`, a `prePrint` row in the cascade's script-test table,
and `script_form::a_pre_print_validation_that_errs_is_asked_at_the_reader_s_level_for_print` (on, warn, off, a warning).

**Queue.** 2318-X05 FIXED r2872 (ADR 7181), 2318-X13 FIXED r2872 (ADR 7182), tests above; Q025 is closed. §K.2 stays
`implemented`, four tests added, note extended. No owner audit file edited. An unreadable config packet the merge
reads is now recorded (`XFA_CONFIG_UNREADABLE`), as the repair census asked. Ten teaching stages were owed a re-read:
the form-field walk's 3 and 6, the PDF/A walk's 2 and 5, the signature walk's whole walk and 1–5. Each was re-read
whole, stands as written, and was stamped.

**Gates.** `final.sh` over the five crates changed, their reverse dependencies (34 packages) and `conformance`, one
run, stamps equal: fmt 0, clippy 101, bins 0, windows 101, nextest 100 (9711 of 9712), audit-diff 0, doc 0,
conformance 100, fuzz 0, model_corpus 0, raster_golden 0, drawn_while_read 0. Clippy and the Windows lint failed on
one `single_match_else` in the config read added for the census, rewritten with `inspect_err`. Nextest's one failure and
conformance's were this record's placeholder. Recheck on the final source, stamps equal: fmt 0, clippy 0 (`pdf-model`,
`xfa-form`, `viewer-core`), windows 0, bins 0, `pdf-model` nextest 0 (3573), doc 0, conformance 100 (this record's
length alone, 539 of 540). Conformance reran on this record: 0 (540).

**Left.** (1) `matchTemplate` built once the data description is read and page 200's subform case is settled.
(2) Q024's open findings: 2316-R03, R04, R06.

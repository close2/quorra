# 2900 — A field heard as it changes, under a substitution, and as read-only or required

Lane 6, in `pdf-viewer-lane6` (`main` at `03736dd2e`). An audit round: queue Q028's three accessibility findings
(review 2325, re-confirmed by audit 2481). Each still held on `main`.

**Y04** (ADR 7405). `viewer_accessibility::republishes` is now an exhaustive `match` over `viewer_core::Command`, with two
arms and no wildcard, so a new variant does not build until it is classified. The rule: a command republishes if it can
change a field's value or state, an optional content group, an appearance, which document is shown, or whether Table
227's `ReadOnly` binds the reader. Anything that runs a document script is on that arm. `Activate`, `CommitField`,
`CancelField`, `Focused`, `Tick`, the script answers, `Audience`, `Clock`, `Presented`, `Print`, `Save` and `Restrict`
join it. A tick republishes, and the ADR states that cost. Deriving the decision from `Open::ink` was weighed and not
taken (ADR 7405 §3). Tests: `reading::tests::what_changes_a_field_or_a_layer_republishes`, `what_moves_only_the_view_
does_not`, and `a_button_that_clears_a_box_is_heard_to_have_cleared_it`: a live `Viewer`, a push button whose ResetForm
clears a ticked box, `Activate`, and a rebuilt `Reading` that publishes the box unticked. `Activate` on a widget performs
its `/A`; it does not toggle a check box, so the reset is the end-to-end case. Y04 closed.

**Y06** (ADR 7406). `tree::publication` (split out of `elements`) publishes a `Form`, `Link` or `Annot` below a
substituted element (one naming an annotation or a field's control) as that element's child, after its runs. The text
between them stays unpublished, and an `Artifact` on the way still silences. Test:
`tests/tree.rs::a_substitution_keeps_what_a_person_can_act_on_below_it`. Y06 closed.

**Y10** (ADR 7407). `viewer_core::FieldFlags { read_only, required }` is on `AccessibilityNode`, filled on both routes and
carried on the confined wire after the control. `tree::elements` sets AccessKit's `read_only` and `required`.
`read_only` is false where the reader's `ChangeReadOnly` level lifted it (ADR 4007). Tests: `untagged_widgets.rs::a_
fields_read_only_and_required_reach_its_widget` (`/Ff 3`, then lifted), `tests/tree.rs::a_fields_read_only_and_required_
flags_are_published`, and the panel round trip, which now carries both flags set. `viewer-ffi` publishes no control, so
it carries no flags (ADR 7407's cost). Y10 closed.

**Teaching.** Read whole and stamped, none corrected: the screen walk's whole walk (`viewer-core/src/lib.rs` gained a
re-export) and Stage 7 (the panels codec gained two flags it does not describe), and the selection walk's Stage 3
(`withhold_hidden` runs before the tree, so a released element cannot bring back a hidden one).
**Ledger.** 14.9.3 and 12.7.4.1 stay `implemented`. Each gains its tests and a sentence. No owner audit file was edited.

**Gates.** `final.sh` over `viewer-core`, `viewer-confined`, `viewer-accessibility` and every reverse dependency
(`viewer-host`, `viewer-device`, `viewer-ffi`, `viewer-gtk`, `viewer-qt`, `viewer-ui`, `print-windows`), plus fuzz because a
public type changed. One run on the final source, with the same stamp at both ends: fmt 0, clippy 0, bins 0, windows 0,
nextest 0 (2479 of 2479), doc 0, conformance 100 (only this placeholder), fuzz 0. Rerun on this record: conformance 0.
`audit-diff`: failed 0, expected 0.

**Left, in order.** Q028: 2326's F02 and F11. Q026's L04 after round 2890 merges.

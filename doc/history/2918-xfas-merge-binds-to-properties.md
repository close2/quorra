# 2918 — XFA's merge binds to properties: `setProperty` copies, `bindItems` makes a field's items

2026-12-15, `pdf-viewer-lane7`, branch `round-2918` on `main` `8a272aa05`. ADR 7549; ADRs 7550 to 7556 and Q2419 are
unused.

- **Step 5** (XFA 3.3 pages 210–213, ADR 7549), in `xfa_form::merge`'s new `properties` module, after step 4 in
  each record's pass. `setProperty` (field, draw, exclusion group, subform; read by the template) copies the one data
  value its `ref` names into its object's own `target`, a snapshot that binds nothing (page 212). Declined by name:
  no target; `setProperty`/`bindItems` as target; a target naming a contained object, a class, an index or a SOM
  root (page 211); `..` in the ref; a `connection` (a web service); a ref not qualified by `$data`,
  `xfa.datasets.data`, `!data` or `$record`, which page 211 evaluates in the Form DOM, where this resolver does not
  reach; a ref naming a group or several nodes (page 210). `relevant`, `use`, `usehref`, `name`, `bind.*`,
  `occur.*` copy to no effect (page 211). `bindItems` (field, `ui` a choice list or check button, else ignored)
  makes items from the set its ref names, from the field's data node where relative, `valueRef` the value and
  `labelRef` the label or the value where absent (page 212); no `valueRef`, `..` in a `valueRef`/`labelRef`, a
  member with no value: declined by name. Copies and items count against `MAX_PROPERTY_COPIES`.
- **Public**: `NodeView` gains `properties` and `items`; `FormDom::draw_properties`; `merge::{Property, BoundItems}`.
  A copy into `value` is kept beside the bound value, so the writer and step 4's default data read the binding.
- **The layout** sets a draw's or a text field's copied `value`, `font.typeface` and `font.size`, and a choice
  list's display label from the bound items (Example 4.71's `Mastercard` for `MC`). Not drawn yet, each named in
  `Layout::declined` as `<object>.<target>`: every other target (`assist.toolTip`, `caption.*`, `border.*`, …), an
  unreadable size, a `value` copied into a non-text field or a non-text draw, a check button's bound items.
- **Tests**: `xfa-form` `merge::properties::tests` — `example_4_70_…` (211), `page_212_a_copy_binds_nothing`,
  `page_211_a_target_that_is_not_the_parents_own_is_declined`, `page_211_early_and_bind_related_targets_…`,
  `page_211_a_ref_outside_the_data_is_declined_by_name`, `page_210_one_data_value_is_copied_or_nothing`,
  `page_210_step_5_reads_the_data_step_4_left`, `page_211_a_draws_value_is_copied_where_it_is_placed`,
  `example_4_71_bind_items_fills_a_choice_list` (212–213), `page_212_a_relative_ref_without_label_ref_…`,
  `page_212_bind_items_is_ignored_without_a_suitable_ui`, `page_212_a_binding_this_merge_cannot_make_…`,
  `copies_past_the_budget_are_named_and_not_made`; `layout::tests` `page_211_a_draw_sets_the_value_and_size_…`,
  `page_211_a_copy_the_layout_does_not_apply_is_named`, `example_4_71_a_choice_list_displays_the_bound_items_label`.
  No earlier test's expectation changed; §K.2's row lists them and stays `implemented`; `doc/todo/78` §4a marks it.
- **Left**: a Form DOM SOM resolver (relative `setProperty` refs), `..` in `valueRef`, drawing the other targets,
  a check button's bound items, page 214's incremental merge; `matchTemplate`, the data description, relational
  data and the instance manager (§4a).

**Gates.** `final.sh` (stamps equal at its start and end): fmt 0, clippy `-D warnings --all-targets` 0, worker bins 0,
Windows lint 0, nextest 0 (9349 passed, 85 skipped), audit-diff 0 (0 failed, 0 expected), doc 0, fuzz 0, `pdf-model`
corpus 0, raster_golden 0, drawn_while_read 0; conf 100 on this record's placeholder and on `xfa_form_boundary`
(test data `</V>`, read as the `/V` key); renamed `Val` and this paragraph written after the run, then on the final
source fmt, `xfa-form`'s clippy and nextest, and conf rerun: fmt 0, clippy 0, nextest 0, conf 0.

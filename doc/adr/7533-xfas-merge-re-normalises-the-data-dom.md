# 7533 — XFA's merge re-normalises the Data DOM (step 4)

Session 2916. Status: **accepted**, built in `crates/xfa-form/src/merge/renormalise.rs` (`Merge::renormalise`,
`Merge::adjust`, `DataDom`, `MadeNode`), `crates/xfa-form/src/merge.rs` (`Data::relocate`, `Data::parent_of`,
`Data::appends`, `FormDom::data_of`, `MergeOptions::adjust_data`) and `crates/xfa-form/src/config.rs` (`AdjustData`,
`Config::adjust_data`). Context: XFA 3.3 pages 182, 199, 202–210, 243 and 891; ADRs 3917, 7285, 7437, 7501. Tests:
`xfa-form` `merge::renormalise::tests::example_4_65_an_address_group_is_added_and_its_values_moved`,
`example_4_66_a_sibling_matched_value_moves_into_the_group`, `example_4_67_a_move_reverses_two_like_named_values`,
`example_4_68_a_data_group_is_inserted`, `example_4_69_a_missing_value_is_created_with_default_data`,
`page_891_adjust_data_0_leaves_the_data_as_bound`, `page_891_adjust_data_neither_1_nor_0_is_declined`,
`an_explicit_or_global_binding_is_not_moved`, `an_attribute_binding_is_not_moved`,
`page_243_each_record_is_renormalised_in_its_own_pass`; `merge::tests::past_the_next_instance_under_a_made_group_is_declined`;
`config::tests::page_891_adjust_data_is_read`.

## The rules, by page

Page 203 makes re-normalisation an option ("XFA applications may provide an option"); page 891's `adjustData` is that
option, `1` ("Coercion of the data is required. This is the default.") or `0`. Pages 206–210 show "all the ways in
which the Data DOM can be altered by re-normalization", and each is built:

1. **A move** (Example 4.66, pages 206–207, and the ancestor matches of Examples 4.65 and 4.68): a data node bound by a
   direct, ancestor or sibling match whose parent group is not the group its form node's nearest binding ancestor
   binds is moved there.
2. **The order** (pages 207–209): a moved or made node is appended after the group's children so far. Example 4.67's
   reversal of two like-named values and Example 4.68's `E` after `C` both need exactly that; the Form DOM is walked
   in document order, so nodes moved into one group keep the template's order (4.68's `B`, `D`).
3. **An inserted group** (Example 4.68, page 208): a subform the data held no group for is given one under its
   parent's group, and its contents' nodes move under it.
4. **A made value** (Example 4.69, pages 209–210): "re-normalization creates a new data value holding default data";
   it holds the field's template default, and the field keeps that default (page 182).

## The readings

1. **What a container is.** One that binds by name: `bind` `once`, named, not transparent (page 193), outside the master
   pages (page 194) and not a button of a named exclusion group (page 196). `bind="none"` and transparent containers
   are looked through to find the parent group, as the binding steps look through them.
2. **What is left where it is.** Page 203's contradiction is a node "bound to a form node even though the nearest
   merge-able ancestor of the data node and the nearest merge-able ancestor of the form node are not bound to each
   other", which is what a match by name produces. An explicit reference names its node's place (page 199), a global
   value is shared by every record outside any (page 176), an attribute is its element's (page 202), and the record is
   the root's whatever its name (page 182); none of the pages' examples moves one, and moving one would contradict
   the page that bound it. They stay.
3. **Where it runs.** After page 202's step 3 in each record's pass (page 243's cycle lists "Renormalize" there), so
   step 3 sees the data as loaded. A move never leaves the record, or puts a group under itself; either is declined by
   name rather than made.
4. **`adjustData` content that is neither `1` nor `0`**, or two `common`s that disagree, re-normalises nothing and is
   declined by name: page 891 lists two values, and guessing a third is not reading it.
5. **`FormDom::bound` counts the binding steps' nodes**; a node step 4 made is held beside the Form DOM
   (`DataDom::renormalised`) and reached by `FormDom::data_of`, so `Matched` and the counts the corpus reports keep
   meaning what pages 181–202 bound.
6. **Page 199's `[n]` under a group the same reference has just made** is past the next instance (index 0) and declined,
   with the groups made on the way taken back; before, the made groups stood and the `[n]` was dropped.

## What the merge tests see

The merge tests of steps 1 to 3 run with `adjustData` 0 (`merge::tests::merged_records`): the chapter's figures of those
steps are drawn "before re-normalization" (the notes under Examples 4.53 and 4.54, and page 203), and every one of them is unchanged. The layout, the
viewer and `pdf-model` merge under the config's value, `1` by default.

## Not built

`matchTemplate` (page 203: re-normalisation "is not done in matchTemplate mode"; the merge refuses that mode, ADR 7181),
an empty merge's Data DOM (section 4a's third round), and a move of a node bound in one record's pass by a later pass's
bindings (records are merged alone, page 243). The cost is in ADR 7534's last section.

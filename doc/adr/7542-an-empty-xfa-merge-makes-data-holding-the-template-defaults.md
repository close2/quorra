# 7542 — An empty XFA merge makes default data holding the template's defaults

Session 2917. Status: **accepted**, built in `crates/xfa-form/src/merge/renormalise.rs` (`Merge::default_data`,
`Merge::by_name`) and `crates/xfa-form/src/merge.rs` (`Merge::bare_data`); the `datasets` writer writes it
(`Datasets::keep`, ADR 7534). Context: XFA 3.3 pages 172, 182, 203–210, 213, 891 and the glossary's *empty merge*
(page 1569); ADRs 7533, 7534. Tests: `xfa-form`
`datasets::tests::an_empty_merge_makes_data_holding_the_template_defaults` and
`an_empty_merge_makes_no_data_where_it_may_not_or_cannot`.

## Context

An empty merge already gave each field the template's default (page 182: "the template may specify a default
values for any field, thereby forcing the field to be initialized with the default value whenever the data does
not fill it"). The Data DOM stayed as it was, so a save of a form whose `xfa:data` held nothing named every change
unkept. Page 172: "Optionally, default data matching the Form DOM may be inserted into the Data DOM." The
glossary: "default data, if defined by the template, is inserted", and page 213 speaks of "values that are
supplied by the template to an empty merge as default values".

## Decision

1. **Under `adjustData` `1` the Data DOM is made to match the Form DOM**, as step 4 makes it for data holding
   nothing (pages 209–210): a record named as the root subform under `xfa:data`, a data group for each subform, and
   a data value for each field and exclusion group that binds by name, holding the default its form node took (empty
   where the template states none, as page 209's made value is), each appended in Form DOM order. The form nodes are
   bound to the made nodes as re-normalisation binds them; the binding steps bound nothing, so `FormDom::bound` is
   unchanged and the merge is still empty.
2. **"Optionally" is decided by the config**: page 891's `0` "does not alter the XML Data DOM", so nothing is made;
   any other value of `adjustData` is declined as before.
3. **Where nothing is made, it is said.** Only where `xfa:data` holds no element: data the packet holds but no
   record of is not set beside a record of this merge's making. A root subform with no name gives the record no
   name (page 182 binds the two whatever they are named, and states no name for a made record): declined by name.
   A container bound globally or by a data reference is left out, its data node lying outside the record's
   structure (pages 176 and 199): declined by name.
4. **The writer writes it**: a save replays the made nodes into the empty `xfa:data` and writes the change to the
   made value, so the packet read back merges to the same values with nothing left to make.

# 8841 — The static half reads the record and global data as the merge does

Session 3080. Status: **accepted** and **built**. Context: XFA 3.3 page 531 (the default record),
page 176 (global data), pages 137–138 (an empty element is a null data value), page 150 (Example
4.31, an empty data group written out); ISO 32000-2 §K.2; review 2318 finding X03. Code:
`crates/xfa-form/src/datasets.rs` (`Datasets::record`, `Datasets::global`, `Bindings::rule`),
`crates/xfa-form/src/merge.rs` (`find_records`, `global_values`). Tests: `xfa-form`
`datasets::tests::the_record_is_the_first_data_group_not_the_first_child`,
`a_value_below_record_level_is_not_global`, `global_and_explicit_bindings_find_their_data`.

## Context

Where the merge does not answer — a `matchTemplate` merge, an empty merge, a field it left
unbound — `Datasets` walks the template's direct path from its own record, and a save writes
there. That record was `xfa:data`'s first child, which can be a data value; page 531 says the
default record is "represented by the first data group", and the merge read it so. Its global data
was any matching leaf in any subtree outside the record, at any depth; page 176 defines it as a data
value "not inside any record but that is at least as high in the hierarchy as a record", and the
merge read it so. The two halves could write a value where neither would bind it.

## Decision

One reading of each, the merge's: `find_records` under the config packet's record rule (carried in
`Bindings`, passed to `keep`), its first record the static half's; `global_values`, the data values
no deeper than the records, shared by the merge's lazy index and the static half. The written
packet's record node is the overlay node of that record, not the overlay's first child.

## Consequences

A packet whose only element under `xfa:data` is empty holds no record (pages 138 and 531): the
merge already took it as no data, and a save now says "the XFA datasets packet holds no data group
for the form" rather than writing into a null data value. Two tests that wrote into an empty
`<order/>` now mark it a data group as Example 4.31 does, and expect the merge's re-normalised Data
DOM, as their non-empty halves already did. No packet in the census starts `xfa:data` with a data
value (review 2318's count); a corpus form with an empty record and no `dataNode` would now be
refused by name on save, which is the standard's reading and a loud one.

# 7501 — XFA's merge binds each record in turn, and a global by the record's index

Session 2912. Status: **accepted**, built in `crates/xfa-form/src/config.rs` (`RecordRule`, `Records`,
`Config::records`) and `crates/xfa-form/src/merge.rs` (`find_records`, `Data::enter`, `Data::adjacent`, `Data::global`,
`Merge::pass`, `FormDom::roots`, `MergeOptions::records`). Takes back the part of ADR 7181 that declined the config's
`record` and `range` by name; the rest of 7181 stands. Context: XFA 3.3 pages 92, 136, 176, 182, 243–247, 530–532
and 903; ADRs 3917, 7181, 7437. Tests: `xfa-form` `merge::tests::example_6_25_each_record_is_merged_in_turn`,
`example_6_23_a_level_makes_every_group_there_a_record`, `example_15_30_records_by_element_type_need_not_be_siblings`,
`page_530_a_range_processes_only_the_records_it_lists`, `page_247_a_global_binds_the_value_of_the_records_index`,
`page_247_record_references_follow_the_current_record`, `records_past_the_budget_are_named_and_the_first_stands`,
`a_config_that_nominates_records_is_followed`; `config::tests::record_and_range_are_read`,
`a_record_rule_not_followed_is_named`; `pdf-model` `xfa::tests::a_config_that_nominates_records_is_followed`.

## What a record is

Several data groups under `xfa:data` are not several records. Page 136 has the data loader take the first, outermost
data group in the document range as the one record by default, and page 531 makes the config's `record` element the
one thing that partitions the range into more: a node level (the start node at 0) or an element type (the first data
group of that local name in document order, then every data group of that name at its depth, siblings or not: page
532, Example 15.30). Only data groups are records. Page 530's `range` lists the record numbers processed, the first
record 0, without changing their order. An empty `record` or `range` states nothing; content that is neither page
531's level nor its type, a range that is not page 530's list, and two `common` elements stating different rules are
named in `Config::unfollowed`, as two pictures for one element are.

## How the passes compose

Page 243's cycle makes a new Form DOM for each record, binds it, and hands it to the layout before the next. This
merge does the same and keeps every Form DOM, each a root of one `FormDom` (`FormDom::roots`, record order): the root
subform binds the record whatever the two are named (page 182), `$record` names it (page 92), and page 202's step 3
runs over that record's nodes alone. The bindings one Form DOM held are let go before the next (`Data::enter`); the
nodes page 199 made stay, being the Data DOM's. Automatic matches never leave the record, since every scope they
search is the record or a group inside it. Page 903 makes loading all at once the default, so every record and
global is resident throughout and `$record[-1]` and `$record[+1]` (page 247) reach any neighbour; a neighbour past
either end is declined by name, since no node can be made under a record that does not exist. `forwardOnly`'s
sliding window is declined by name (page 247 has it decide which global and which neighbour are loaded).

The layout lays out the first root, which is what an interactive processor shows (page 244's note: it does not
move to the next record on its own). The others are merged and named in `declined` as not laid out; laying each out
on new pages (page 531) is `doc/todo/78` section 4b's.

## A global, and its index

Page 176 defines global data as a data value inside no record and at least as high as one; a value no deeper than
the records is inside none. Page 247 searches it as though the Data DOM were flat, and of several of the field's
name binds the one whose index is the current record's number, leaving the field unbound past the end; one alone
binds every record (Example 6.25). The record's number is its index in the document (page 530's numbering), not
its position among the records `range` keeps. A global's attributes bind nothing (page 247), and none is sought.

**A reading, and the one single-record question.** Page 247 says that in non-record mode there is no global data.
Page 92 defines non-record mode's `$record` as `$data`'s only child, which leaves no value outside it, so the two
agree for every document with one child under `xfa:data`. Where there are several, page 136's default record is the
first data group and page 531 has what lies outside it "passively supply data", so the merge keeps binding a global
there, as it did. No single-record document's Form DOM changes, except one whose config states `record` or `range`,
which is now followed rather than named (page 531).

## Cost

The default path gains a per-merge `Vec` of one record and, where a global field asks, a map of `xfa:data`'s
values, built once. Each further record is one more walk of the template, all bounded by `MAX_FORM_NODES` across
the passes; past it the records left are named and the first Form DOM, page one's, stands. Merging the records
after the first is work page one does not need, and only a form whose config states `record` pays it: a deliberate
cost, taken so that one `FormDom` answers for every record, and a lazy merge of the later records is left to the
layout that will read them (section 4b).

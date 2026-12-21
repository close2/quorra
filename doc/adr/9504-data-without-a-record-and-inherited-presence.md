# 9504 — Data without a record keeps its globals, and `presence` is inherited

Session 3163. Status: **accepted**, built in `crates/xfa-form/src/merge.rs` (`Data::new`, `Data::record`,
`Merge::make`, `FormDom::unrun_initializers`) and `crates/xfa-form/src/template.rs` (`Presence::within`). Context:
review 2374's L05 and L06; XFA 3.3 pages 67–68, 136, 172, 176, 182 and 247; ADR 4412.

## Data without a record

Page 172's empty merge "does not use data from the Data DOM"; page 176's global data is "any data value that is not
inside any record but that is at least as high in the hierarchy as a record". A value directly under `xfa:data` is
global whether or not a record stands beside it, so data holding values and no data group is data: the merge keeps it,
the root subform binds nothing (page 182's current record is a data group, and there is none), a `global` field binds
its value, and a `$record` reference is declined by name. Only an `xfa:data` holding no element is an empty merge,
which is where ADR 4412's default data goes.

Two readings, each a choice: the one pass over such data is numbered 0, so of several same-named globals the first
binds (page 247 matches a global's index to a record's number, and there is no record); and step 4 has no record to
rearrange (pages 203 and 243), so nothing is re-normalised.

## Inherited presence

Page 68: "the inner containers inherit the outer container’s restricted behavior regardless of their presence
values". Its table orders the four values by the phases each takes part in — `visible` five, `invisible` three,
`hidden` two, `inactive` one — so a Form DOM node carries the most restrictive of its own value and its parent's, which
is what the layout reads. Page 68 also suppresses an inactive container's events, so its `initialize` would run at no
script level, and `unrun_initializers` — what the window says was withheld (`doc/todo/78` section 5) — leaves it out.
The stated value is not kept beside the effective one: nothing reads it yet, and a script that changes a presence
would recompute the subtree from the template.

# 9615 — The merge's lookups are linear, and its work and text are bounded

Session 3190. Status: **accepted**, built in `crates/xfa-form/src/merge/data.rs`, `merge.rs` and `datasets.rs`.
Context: review 3169's X04; ADRs 3917 and 7437; XFA 3.3 page 199.

`MAX_FORM_NODES` bounds the nodes a merge makes and not what it looks at. Each match filtered every data node made so
far, a `[*]` listed its members again at each instance, and the writer replayed each moved element over all the others.
Each grew with the square of the instances.

- **Lookups.** The Data DOM is a module of its own. It finds a group's children by name in a table made the first time
  the group is asked, and keeps a cursor past the ones already bound. A made node is listed under its parent and name.
  A reference's list of members is kept with its own cursor.
- **Work.** Every data node looked at is a step, and a merge takes at most 2^28 of them, a thousand for each form node
  it may make. **Text.** The form nodes' values together hold at most four times a packet: a global value is copied
  into every field that binds it. Passing either refuses the merge by name, or names the records not merged where an
  earlier record is already whole.
- **The writer** finds a data node's form node, its enclosing declarations and its moves by table.

The bounds are principle 3's; the standard states none. Growth is judged by counts of nodes looked at, never by a clock.

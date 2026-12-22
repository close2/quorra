# 9616 — A data group named as an exclusion group is its long format

Session 3190. Status: **accepted**, built in `crates/xfa-form/src/merge.rs` and `datasets.rs`. Context: review 3169's
X07; XFA 3.3 pages 196 and 197, Example 4.61.

Example 4.61 encloses the buttons' values in a data group named as the exclusion group is. The merge matched an
exclusion group to a data value only, so the group stayed unbound and its buttons, with no scope to match in, too.

- An exclusion group binds the first free node of its name, a value or a group. Bound to a group, it is the long
  format: it has no value of its own, and its fields bind inside it by name.
- **Read back**, the group's value is the on value of the button whose data holds it.
- **Written**, the chosen button is given its on value and every other its off value. A button with no data value of
  its own is a refusal by name: the writer does not invent the producer's structure.
- Data with no node named as the group binds the buttons by the ancestor match, as before.

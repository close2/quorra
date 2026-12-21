# 9546 — A subform set's order, bookends and overflow, and a group's short format, reach the page

Session 3177. Status: **accepted**, built in `crates/xfa-form/src/layout.rs` (`lay_set`, `group_value`, `flow_opened`),
`layout/paginate.rs` and `layout/leaders.rs`. Context:
review 3169's X06, X10, X12 and X20; XFA 3.3 pages 196, 280, 314–325, 349, 625, 791, 851 and 852; ADRs 7605 and 7637.

A subform set has no node of its own in the layout, and four things a template says were lost with it.

- **Order.** An `unordered` set's members are laid out as the merge left them, the matched ones first and in data
  order (pages 349 and 852). An `ordered` or `choice` set's Form DOM order is its template's, so one order serves all.
- **Bookends and overflow.** Page 314 associates leaders and trailers with "a subform or subform set". A set's bookend
  is laid about its members, its overflow leader and trailer at each cut through them, its overflow target followed.
  Its assertion stands between its members' and its parent's, by page 324's inheritance. A *break* stated by a set
  stays declined by name.
- **A group's value.** In the short format (page 196) the data binds the exclusion group and its fields "rely on the
  value of their parent exclusion group to determine whether they are on or off". A button of a bound group is on
  where its on value is the group's; its own value is asked only where the group holds none.
- **A group in a row.** A group that states no `layout` inherits its container's flow (page 280), and inside a table's
  row that is `row`. It inherited; it did not say `row`, so it is a cell, not a row outside a table.

# 9544 — A cut is found by its height, and pagination counts its looks

Session 3177. Status: **accepted**, built in `crates/xfa-form/src/layout/cuts.rs`, `layout/paginate.rs` and
`layout/table.rs`. Context:
review 3169's X03; XFA 3.3 pages 290–294, 311–314 and 327–332; ADRs 7613, 7669 and 9543.

`MAX_LAYOUT_NODES` bounds what a layout makes, not the work of cutting it: a form of N members over N pages is cut N
times, and each cut looked at every member, every line of a long text and, one member at a time, up an adhesion chain.
Doubling a chain took 12.1 million looks to 50.0 million; doubling a table's rows, 0.40 million to 1.58 million.

Each list of members and of lines is held sorted by its tops, beside the lowest bottom any span reaches up to each
place. What a height crosses then lies between two searches by halving, and only that is looked at. An adhesion chain
is a stretch with one end, found the same way; a table's plan indexes its members in one pass; a leader's list is
rewound from its end. The same doublings now double the looks, which the tests assert.

One shape stays square by its nature: members that all reach past every page are crossed by every cut. So the looks
are counted and held to `MAX_LAYOUT_LOOKS`, 64 for each node of the budget, and a form past it is
`LayoutError::TooMuchWork`. XFA 3.3 states no limit; the number is this program's.

**Cost in readability**: a cut is no longer one filter over the members. `cuts.rs` holds the two structures, so that
`paginate.rs` still reads as the pagination chapter does.

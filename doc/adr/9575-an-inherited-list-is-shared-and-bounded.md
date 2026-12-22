# 9575 — An inherited list in rich text is shared and bounded

Session 3181. Status: **accepted**, built in `crates/xfa-form/src/rich_text/style.rs` (`MAX_LISTED`,
`MAX_LISTED_BYTES`, `MAX_TAB_COUNT`). Context: review 3173's S03; XFA 3.3 pages 1201 and 1205–1206; ADR 1634.

`font-family` and `tab-stops` are lists that every element inside inherits, and the reader copied each at each
element: a hundred thousand stops over some thousands of paragraphs of a few bytes each is memory without bound from
a small string. Each list is now behind an `Arc`, one copy however many runs inherit it, and keeps at most 64 entries
of at most 1024 bytes in all. XFA 3.3 states no limit, so the bounds are principle 3's and not a reading; what is
past one is named among the string's unapplied properties. The same bound was missing beside them: `xfa-tab-count` was
taken as written, and is held to 1024 and named.

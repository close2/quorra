# 9578 — A rich paragraph's flow controls govern its split

Session 3181. Status: **accepted**, built in `crates/xfa-form/src/layout/{rich,cuts}.rs`. Context: review 3169's X16;
XFA 3.3 pages 1193–1198 and 292; ADR 9544.

`orphans` and `widows` stated by a paragraph's markup stand in the `para`'s place for its own lines, and
`page-break-inside: avoid` keeps the paragraph whole; a paragraph kept whole that no region is tall enough for is
still laid down, by ADR 9543's rule that a page takes something. `page-break-before` and `page-break-after` other than
`auto` are declined by name in a paginated layout: carrying them out needs a break inside one object's text, which the
pour does not have. `left` and `right` are read as `always` and `inherit` as `auto`, page 1194's words.

A field's or a note's text in a PDF is one box with no page to break, so the four act on nothing there and nothing
is said of them.

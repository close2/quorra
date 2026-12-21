# 9545 — A duplex form ends on a back surface, and a missing one is a warning

Session 3177. Status: **accepted**, built in `crates/xfa-form/src/layout/paginate.rs` (`Pager::back`). Context:
review 3169's X19; XFA 3.3 pages 302–308; ADR 7613.

Example 8.27 (page 306) ends on the front of a sheet with nothing left to lay down, "so it renders another blank page
for the back of the sheet". A `duplexPaginated` set therefore ends on an even page: the page area chosen for the back
is the one that qualifies for a blank even page, by the same search every other page takes.

Page 304 calls it an error where no page area qualifies for a page a form needs. For a page that must hold content
this reader follows it. For the back of the last sheet it does not: every mark the producer specified is already on
the pages before, and refusing the whole form for a page of nothing would lose them. The form is shown without that
page and the reader is told. This is a choice against the letter of page 304, made because the program is a viewer.

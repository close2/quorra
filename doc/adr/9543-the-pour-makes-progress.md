# 9543 — The pour makes progress, and a page is charged when it is laid down

Session 3177. Status: **accepted**, built in `crates/xfa-form/src/layout/paginate.rs` and `layout/leaders.rs`. Context:
review 3169's X01 and X02; XFA 3.3 pages 295, 298, 301, 314–326; ADRs 7613, 7637 and 8230.

## The rule

Two small templates paginated for ever: an overflow whose `target` is a content area too small for the object that
overflows, and a page set whose repeating member holds no content area. The standard names both dangers. Page 295 lets
an object override a content area's boundary because refusing would leave "both the current and next content areas
empty" and the processor "churning out page after page of boilerplate with no content"; page 298 forbids a page set or
page area of pure boilerplate to repeat without limit.

One rule is taken from the two, and every loop of the pour is held to it: **a page laid down either takes some of the
galley or is asked for by a count that ends** — a break, a minimum, an occurrence limit. So:

- a content area is left empty only for one that takes something, and that is asked of the very slot the pour will go
  to next: its overflow's target, the leader it will carry, the trailer it must reserve and the break that will end
  it. A look at the document-order next area answers a different question, and four of the endless templates found
  here (a leader that leaves no room, a trailer that leaves none, a break under a leader taller than its content
  area, a target too small) differ from the review's only in which of those the look left out;
- a page set with no content area below it, or whose content pages may occur no time at all, is entered once, and the
  form's reader is told, page 298's limit being what stopped it;
- a break that stands where the pour stands is always taken.

## The budget

Every sheet is charged against `MAX_LAYOUT_NODES` when it is laid down, so a minimum or an `initial` of four thousand
million costs the budget and not the memory. A form past it is `LayoutError::TooLarge`, naming the bound, and never a
shorter form: a missing page would be a page the producer asked for and nobody was told about. A leader's `initial`
count is cut at the merge's bound of form nodes and the cut is declined by name.

A form whose every content area has no height is asked for by no count and takes nothing; it ends on the budget with
the same error. Page 295's override would lay each object there whole, one to a page of nothing, which is no page a
producer specified.

## Rejected

A cap on the number of pages alone. It ends the hang and leaves the wrong pages in front of the reader up to the cap.

# 3177 — Every page the pour lays down takes something

2026-12-21, `pdf-viewer-lane7`, branch `round-3177` on `round-3163` `ac1861057`. ADRs 9543 to 9548 (9549, 9550
unused); no question. Lane 7, XFA layout: review 3169's groups G1 and G3, and of G5 X05 and half of X15. Each test
was red on the old source first; the endless ones under a memory and a time cap.

- **G1, one rule** (ADR 9543): a page laid down takes some of the galley or is asked for by a count that ends (pages
  295 and 298). X01's two templates end, and so do five more routes the rule found: a leader or a trailer that leaves
  no room, a break under a leader taller than its area, a set whose content page may not occur, areas of no height.
  X02: each page is charged when laid down, and past the budget the layout is an error that names it.
- **X03** (ADR 9544): a cut is found by its height (`layout/cuts.rs`, new) and its looks are counted and bounded; an
  adhesion chain, a long text, many members and a table's rows double their looks where they quadrupled them.
- **X17** a rich `draw` that may split splits (page 292). **X19** (ADR 9545) a duplex form ends on a back surface; no
  page area for it is a warning, not page 304's fatal error.
- **G3** (ADRs 9546, 9547): X06 a group bound in the short format turns its button on; X10 an unordered set in data
  order; X11 a value with no picture by its locale's default; X12 a set's bookend and overflow carried out; X18 null
  and zero clauses; X20 a group as a row's cell.
- **G5**: X05 (ADR 9548) text broken in linear work. X15's first-line indent of a list item is ignored (page 1214).
- **Census** (`xfa_page_one_census`): 28 of 53 fetched and 4 of 7 held generated whole, before and after. Held files
  identical; three fetched pages gain marks: `xfa_bug1735738` its null clauses' prompts, `xfa_bug1729877` and
  `xfa_bug1721600` two commands and one (the first's data
  names the button of two groups; the one command of the second was not traced).
- **Left.** X15's innermost list margin and X16's flow controls, both in the markup reader `pdf-model`'s fields and
  notes share; G2 (merge) and G4 (template reading) whole; a subform set's break, still declined by name.

**Gates.** `final.sh` over `xfa-form`, `pdf-model` and every reverse dependency (33 packages), on `round-3163`
`ac1861057`, not on `main`'s tip, which that unlanded commit parts it from; the stamp equal at start and end: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 100 (10267 of 10268; the failure is `quorra-transform`'s
`every_verb_writes_what_the_in_process_route_writes`, the straddled second record 3163 names, fixed on another
branch), rustdoc 0, conformance without `records` 0 (566 of 566), fuzz 0. Then `records` alone: exit 0.

# ADR 9817 — A page a removed transfer function reached is drawn both ways, and what changed is told

Status: accepted (`doc/questions/A2654`, the owner, 2026-12-22). Extends ADR 9431, whose `evidence` key it carries out.

## The problem

ISO 19005-2 and ISO 19005-4 section 6.2.5 forbid a graphics state's `TR` and any `TR2` but `Default`. ISO 32000-2
§10.5's function decides what a screen shows, so removing it may turn a page into its negative or move no pixel.
`doc/pdf-a-conversion-limits.md` section 4.8 asks for the page drawn both ways before the function goes. Three
shipped profiles asked for that at PDF/A-4f and PDF/A-4e with `evidence = "always"`. Nothing drew it, so they refused
every such document.

## The decision

1. **The source is drawn twice**: as it stands, and with the removal and nothing else made in it. The difference is
   then the function's own and no other rewrite's. The second file is the one ADR 3558's proof makes, and is never an
   output.
2. **The pages are those that reach a function other than `Identity`**, through their resources, their content or an
   annotation's appearance. A halftone's function removed in the same conversion is compared with them.
3. **Every pixel counts.** Both drawings are this reader's, by the oracle backend, at 72 pixels an inch: one pixel to
   a unit of user space. A pixel that differs at all is changed, and the count is given against the page's whole.
4. **A page not drawn both ways is named with the reason and is never counted as unchanged.** The bounds are 256 pages,
   67 108 864 pixels for each of the two drawings over the document, and this reader's own bounds inside a page.
5. **It is told in two places**: the report's `pages_drawn_twice`, and the removal's own `xmpMM:History` entry, after
   what each function said. Pages next to one another with the same finding are one sentence there. Because the row
   keeps the function as a file, a packet that takes no entry does not stop the removal (ADR 9818).
6. **`always` names every page; `when-it-changes` names a page that changed or was not drawn**, and the history counts
   the ones that stayed the same.
7. **The comparison withholds nothing.** The function is kept as a file and in the history whatever the pages show, so
   a page that changes, or could not be drawn, does not turn the conversion into a refusal.

## Consequences

`keep-everything`, `no-data-loss` and `state-every-loss` convert such a document at 4f and 4e. Their rows at the other
targets are as they were: no file can hold the function there. A row without `evidence` draws nothing and costs
nothing. A row that asks pays for two interpretations of each page reached, and two rasters where the drawings differ:
1 600 million instructions for one page of 484 704 pixels (`issue6931_reduced.pdf`, given a `/ModDate`), under
the bounds of point 4. That file as it stands states no date, so Table 45 refuses to keep its function (ADR 2820).

**`evidence` is carried out beside `preserve` alone.** Beside any other remedy the key is refused by name when the
configuration is read, as every other combination this version does not carry out is: nothing would be drawn, and an
operator who asked for the comparison would not be told. Drawing it beside `discard` too is worth building. It needs a
member of the plan that no `preserve` row carries, and the plan is built whole in one of the owner's audit tests.

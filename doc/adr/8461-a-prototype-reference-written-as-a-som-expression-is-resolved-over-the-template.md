# 8461 — A prototype reference written as a SOM expression is resolved over the template packet

Session 3032. Status: **accepted**. Context: the template reading followed a prototype reference by XML ID only and
recorded every `use` written as an expression and every `usehref` of `#som(...)` as not followed (ADR 8447 holds the
page back for each). A `usehref` with the URI `.` was taken for an external document.

## What the pages state

- Page 226: a `use` holds "#ID" or "expression", "a SOM expression"; page 227: a `usehref` holds `#ID`, `URI#ID`,
  `#som(expression)`, `URI#som(expression)` or `URI`; "When a URI is not supplied the prototype is in the referencing
  document", and versions before 2.6 "showed "." used as the URI to refer to the current document".
- Page 227: a `usehref`'s expression "is resolved in the context of the root XFA node, xfa". Page 360, of break
  targets: "This is consistent with the rules for evaluating prototype references using SOM expressions; the using
  object supplies the context" — the only context the chapter gives a `use`.
- Page 226: "the reference must refer to a single element that is located in the template packet of the document and
  is of the same type as the referencing element".
- Chapter 3: a nameable element is named by `name` (page 93), a `traverse` by `operation` (page 94), an element that is
  not nameable by its tag (page 97, `$config.present.copies`); a nameable element left unnamed, an `area` and a
  `variables` are transparent (pages 94–96); "Transparency is limited to nameable objects" (page 96); page 114's
  search for an unqualified expression; page 119's `[0]` for a qualified one; page 103's `parent`.

## Decision

`prototype::by_som` resolves both forms with chapter 3's grammar (`som::parse`, shared with the layout's resolver) over
the template packet as it is written — not over the tree being resolved, whose copies depend on the order references
are met. A `usehref` whose URI is empty or `.` names this document. The nameable elements are listed from chapter 17's
syntax summaries (those stating `name="cdata"`). A `proto` is not nameable and therefore opaque (Q2533); where an
expression names an element only through one, it is resolved again with `proto` transparent to say so. Loops and the
chain bound stay as they were (`Stop::Loop`, `MAX_CHAIN`); the grammar's bounds hold (`MAX_EXPRESSION`, `MAX_STEPS`,
`MAX_VISITS`). A `#proto` step, which the layout's resolver declines as no object to lay out to, is now declined where
that resolver matches a step, so that a prototype reference may take it.

Not followed, each by name: an unqualified name matching several at a level whose index pages 115–119 would infer (page
226 asks for one element), relative indexes, `[*]`, predicates, `..`, `$form` (the Form DOM is made after prototypes are
resolved, page 225), any packet but `template` from `xfa`, and every other URI (an external document is not fetched).

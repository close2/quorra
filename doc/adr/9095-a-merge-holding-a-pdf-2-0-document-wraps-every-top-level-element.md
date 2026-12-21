# 9095 — A merge holding a PDF 2.0 `Document` wraps every top-level element, in source order

Session 3112. Status: **accepted, built** (`pdf-transform`'s `structure::Carry::wrap_documents`,
`wrap_for_part_1`, `finish`, `report`). Supersedes ADR 1474's population of the wrapper and refines
ADR 4888. Context: review 2370 finding T03; ISO 32000-2 Annex L Table L.2, §14.8.2.5.1; ISO
14289-2 section 8.2.5.2.

## The question

ADR 1474 wrote Annex L's one `Document` only where PDF 2.0 `Document`s came from two or more
sources, and it held only those `Document`s. Two cases fell outside it. (a) One source's root held
a PDF 2.0 `Document` and another's PDF 1.7 elements: the merged root held both, two children
where Table L.2's first row gives `StructTreeRoot` exactly one `Document`. (b) Sources A and C held
PDF 2.0 `Document`s and B, between them, did not: the wrapper took A's place and held A and C,
B followed it, and §14.8.2.5.1's "depth-first traversal of the document's logical structure
hierarchy" read the merge as A, C, B. Neither was said.

## The decision

- **Where any top-level element is a PDF 2.0 `Document` and they come from two or more sources,
  every top-level element goes inside one `Document` of that namespace, in source order.** One such
  element beside anything else is already a second child of the root. Table L.2 lists `Document`,
  `Part`, `Sect`, `Div` and the rest among a `Document`'s children at `0..n`, and an element in PDF
  1.7's namespace is outside the annex, whose rules bind parents and children "in the standard
  structure namespace for PDF 2.0", so it may sit under the wrapper as its producer wrote it.
- **The wrapper is the root's only child by construction.** It no longer lists the elements it
  holds; it holds every top-level element, so `finish` writes `/K [wrapper]` and no ordering of
  wrapped against unwrapped elements remains to get wrong. ADR 4888's part 1 wrapper is the same
  shape in the default namespace, used where no PDF 2.0 `Document` is among the elements.
- **The warning says what was wrapped**: how many elements, how many of them PDF 2.0 `Document`s,
  and that the rest were written beside them by another source. The part 1 wrapper's warning names
  ISO 32000-1's 14.8.4.2 rather than Annex L, which it had borrowed.

A single source crosses as written, as ADR 1474 decided: the annex binds the file that held them.

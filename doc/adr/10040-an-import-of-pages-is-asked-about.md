# 10040. An import that adds pages is asked about

Status: accepted. Session 3286. Finding 3206-W15. Clauses 12.7.8.3.3, 12.8.2.2, 7.6.4.2.

## Context

An FDF file is held while the reader's levels are asked (ADR 8357). The question looked at the file's `/Fields` and at its
`/Annots`. Table 246 forbids `/Fields` beside `/Pages`, so a file of pages was applied at every level: a page was added to a
document that withholds that, and a template's `/Fields` under a `/Rename` of false changed this document's own values.

## Decision

- Adding a page by an import is `Operation::Assemble`, at the reader's level for it. Table 22's bit 11 names inserting pages.
- What a certification says of it is what it says of filling in a form. Table 257's second level permits "instantiating page
  templates" beside filling in, and its first permits no change. `asserted_in_place` stays as it is for every other way a page
  is put into a document, because no level names those.
- A template's `/Fields` count as filling in where `/Rename` is false, since they land on fields this document has. Where it is
  true they are values of the added page, and the page is what is asked about.
- One question is put for one file. The strictest verdict is carried out, as before.

A page that comes from another file is asked about again when that file comes (ADR 10046).

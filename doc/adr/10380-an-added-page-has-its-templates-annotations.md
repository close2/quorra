# 10380 — A page added from a template has that template's annotations

Status: accepted. Session 3363. Finding 3362-C05. Clauses: ISO 32000-2 §12.5.2, §12.7.7, §12.8.2.2.2 Table 257. Extends ADR 10358.

## Context

A page added at level 2 was compared with a template of the signed document by its content, resources and boxes. Its annotations
were asked only whether each was one the update could place. A page could leave out the ones its template has, such as a stamp that
says "void", or show one that belongs to another page.

## Decision

1. The added page shows every annotation of its template, in the template's order: the same object, or a copy the update wrote that
   differs in nothing but its page and its date. §12.5.2 has an annotation be "referenced from the Annots array of only one page", so
   the copy is what a careful program writes.
2. Any other annotation on it is one the update added, and is judged by itself. So a copy, and a new one, need level 3.
3. An object both states hold that is not the template's was put on that page by nobody, and the page is not the template's.
4. What an update placed as a field filled in or a signature on one page is taken back where a second page lists it too.

## Consequences

One held file has templates and adds no page from them, so no verdict of a held file rests on this.

Tests: `revision::tests::what_a_change_was::a_page_with_what_its_template_lacks_is_not_that_template`,
`a_field_filled_in_is_not_placed_on_an_added_page_as_well`.

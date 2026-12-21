# 9318 — A page label's bound is asked of the pages the page tree holds

Status: accepted. Session 3140. Answers review 2387's Y11. Amends ADR 3967. Clauses: ISO 32000-2 §12.4.2,
§7.7.3.2.

## Context

ADR 3967 writes a label's numeric portion in decimal past the style's bound and records
`model/page-label-past-a-bound` once per document. Whether a page passes the bound was asked of the page tree
root's `/Count`, read raw. A root stating no `/Count`, or one of zero, therefore ended the last range at zero
pages: only its `/St` was asked about, and the second page of a range starting at `/R` 3999 was written `4000`
with nothing said.

## Decision

`PageLabels::read` asks `passes_a_bound` of `Pages::new(document).len()`, the page count every caller of
`PageLabels::label` asks by: `/Count` where it is believed, and the leaves counted where it is absent or
unusable (§7.7.3.2's `/Count`, ADR 4459). The read is the one `Pages` keeps in the document's derived store, so
it costs nothing a caller has not already paid.

The finding's other case is a `/Count` that is a believed number smaller than the pages the tree holds. There this
reader shows the believed number of pages, so no caller asks the label of a page past it. The label is not
written past the bound for any page this reader holds, so there is nothing for the repair to record.

**Rejected:** recording the repair from `label()`. The function holds no document and has some thirty callers,
including owner audit tests. A document reference would change every one of them to record a repair that the
read can already decide.

Test: `pdf-model` `page_label::tests::the_bound_is_asked_of_the_pages_the_tree_holds`.

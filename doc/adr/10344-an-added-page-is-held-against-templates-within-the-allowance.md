# 10344 — An added page is held against the templates within the comparison's allowance

Status: accepted. Session 3352. Finding 3251-L03. Clauses: ISO 32000-2 §12.7.7, §12.8.2.2.2 Table 257. Extends ADR 9898.

## Context

Whether an added page is an instantiated template is asked of each added page against each template the signed revision
holds: the content, what it is drawn under and every entry that says something of the page. The file may let all pages and
all templates name one content stream and one resource dictionary, and lets them differ in an entry compared last. The work
was then pages × templates × entries, and none of the three is bounded by the others.

## Decision

The comparison pays for this reading from the allowance ADR 9898 gave it for arrays that pages share. A page's entries are
counted once, at every depth they are written to. That number is taken for the page, and again for each template whose
content has the same length, beside the bytes of the content. Where so much is not left, the page is not judged a template's.

## Not chosen

Keeping the answer for each pair of shared objects: the objects a page and a template name may be shared in part, and the
table of pairs is itself the product.

## Consequences

A page past the allowance is reported as a change nobody could classify. No honest file is near it: the allowance is 2^24
entries.

Test: `revision::tests::what_a_change_costs::resources_added_pages_and_templates_share_are_compared_as_far_as_the_allowance`.

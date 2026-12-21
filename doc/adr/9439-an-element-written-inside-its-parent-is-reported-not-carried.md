# 9439 — An element written inside its parent is reported for what it is, and not carried

Status: accepted. Session 3155. Answers review 2370's T09. Clauses: ISO 32000-2 §14.7.2, Table 355
(`/P`, "( Required; shall be an indirect reference )"), §14.7.5.4.

## Context

`pdf-transform`'s structure carry (split, merge and the page operations) rebuilds a source's
hierarchy by reference: each kept element gets an output slot through `Carry::number`, and its
children's `/P` and the parent tree name that slot. An element written as a direct dictionary in
its parent's `/K` has no object of its own, so no child can name it and no parent-tree array can
either. The carry skipped such an element with its subtree and counted it under the elements
"dropped for reaching no page the output holds". That reason was false whenever the element's
content was on a carried page.

## Decision

The carry counts these elements apart from the ones that reach no page and reports them by their
form: "Table 355: N structure element(s) are written directly in their parent's /K rather than as
objects of their own, and are not carried, with what they hold". The count of elements dropped
for reaching no page no longer includes them.

The carry still does not write them. Doing so means giving a direct element an identity in the
walk, a reserved slot in the numbering and a member in the parent-tree arrays, which the source
states as null because a parent-tree array cannot name a direct dictionary. Redaction already
restates such elements as objects of their own (ADR 3809), so that construction is the model.

## Cost

The content of a direct element and its subtree keeps no structure in the output, and the person
is told that, with the reason. Carrying the element is the remaining half of review 2370's T09, and
the audit queue keeps that half open.

# 10440 — An appearance is a form, and the table of changes asks both ways

Status: accepted. Session 3378. Finding 3375-C09. Clauses: ISO 32000-2 §8.10.2 Table 93, §12.5.5, §12.8.2.2.2. Extends ADRs 10378 and
10385.

## Context

The table of changes asked that what comes out permitted is on a list written by hand. A comparison that refused every honest change
passed it, and two lines of the list let anything through: whatever a field's `/AP` named, and whatever took the place of an
appearance beside a field filled in. The comparison did let it through: a note, a page or an action named there was "the appearance of
a field".

## Decision

1. **What an `/AP` names is claimed where it is an appearance** (§12.5.5): a form `XObject`, or a dictionary of them by state. A stream
   that leaves out `/Type` or `/Subtype` is one, since readers draw it; one that says it is something else is not. An icon is a form.
   Nothing an appearance draws with is a page.
2. **The table holds the first level that permits each change against the list exactly.** A refusal of a change on the list fails,
   unless it stands in a second list of refusals that are too strict, each with its reason. That list
   has two: an entry that names a new null object, and a signed store that is written again and then left for another.
3. The table also writes each entry's absence, the shapes of ADRs 10434 to 10437, two updates in a row, and an update in
   cross-reference and object streams.

Test: `revision::tests::every_change_is_permitted_or_reported`.

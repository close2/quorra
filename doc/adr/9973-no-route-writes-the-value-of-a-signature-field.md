# 9973 — No route writes the value of a signature field

Status: accepted. Session 3273. Review 3272 finding C12, and what round 3271 left open. Clauses: ISO 32000-2 §12.7.5.5, §12.7.5.2.2,
§12.7.6.3, §12.7.8.3.2. Amends ADR 9965.

## Context

§12.7.5.5 makes a signature field's value its signature dictionary. ADR 9965 kept a script's text out of it. Four other routes
wrote there: form data that is imported, a host's own call, a reset, and a calculation's result. A saved document then had
no signature where it had one, with nothing said.

## Decision

1. **One question, whether a field has a value a person or a program may give it, is asked on every route**: import, a host, a
   reset, a script, a calculation. A signature field and a push button (§12.7.5.2.2) have none.
2. **A value an import states for such a field is left out and named** among what the import did not do. The rest of what the
   import states of the field is taken.
3. **A reset leaves a signed field as it is and says so.** §12.7.6.3 resets the fields "to their default values", and a
   signature field that states no `/DV` would lose its `/V`. The clause speaks of values a form was filled in with; a
   signature is an act over the whole document. That is this reader's choice, and it is told each time it is made.

## Not chosen

Removing the signature on a reset and saying so: what is lost cannot be made again by the person who resets.

## Consequences

A host that cleared a signature by setting an empty text no longer does.

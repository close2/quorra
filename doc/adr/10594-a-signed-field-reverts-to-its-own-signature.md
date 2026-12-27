# 10594 — A signed field reverts to its own signature, and may name what its seal draws

Status: accepted. Session 3410. Clauses: ISO 32000-2 §12.7.4.1 Table 226, §12.7.6.3, §12.8.2.2.2 Table 257. Amends ADR 10379.

## Context

ADR 10378 asks every reference an update wrote where it stands, and a signature was looked at only as a field's `/V`. A signing program
that names it in the field's `/DV` too was told that it had changed the document: three signatures of `DSS-2191-10.pdf` were refused at
the levels that permit signing. The other way round, `/DV` was let through whatever it held. An update could sign, and have the
field revert to the certification, to a third signature or to a text.

## Decision

1. **`/DV` goes with a signature where it is that signature**, the same reference or the same words as the field's own `/V`. Table 226 has it
   be "The default value to which the field reverts when a reset-form action is executed" and gives it the format of `/V`, so a reset
   leaves the field as it was signed. Any other value but null is no signing, and neither is a `/DV` on a widget that states no `/V`.
2. **A field that waited for its signature may gain what an added one may state**: that `/DV`, a `/DR` for what the seal draws (ADR 10379,
   point 7), and the empty entries of ADR 10595. It gains them; one that stood and differs is a change.

## Not chosen

*Admitting what only a `/DR` names.* Table 224 gives `/DR` to the form, and no table gives one to a field. It shows nothing, and an
object it alone names is one nobody looked at. An update that adds such an object stays refused.

*Letting a reset be the reader's own affair.* The reset is an operation of the document's own, and what it leaves in the field would be
what the update wrote and nobody signed by.

## Consequences

`DSS-2191-10.pdf` #0, #1 and #2 are permitted again at levels 2 and 3. A signed field whose `/DV` is anything else is newly refused; none of
the 53 held files compared has one.

Tests: `revision::tests::what_a_signature_brings::a_signed_field_may_revert_to_its_own_signature`,
`a_signed_field_that_reverts_to_anything_else_is_not_signing`, `a_new_signature_is_no_other_fields_default_value`,
`a_signed_field_names_what_its_seal_is_drawn_with`.

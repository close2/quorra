# 10594 — A signed field reverts to its own signature, and may name what its seal draws

Status: accepted. Session 3410. Findings 3411-C03 and C04. Clauses: ISO 32000-2 §12.7.4.1 Table 226, §12.7.4.2, §12.7.5.5, §12.7.6.3, §12.8.2.2.2 Table 257. Amends ADR 10379.

## Context

ADR 10378 asks every reference an update wrote where it stands, and a signature was looked at only as a field's `/V`. A signing program
that names it in the field's `/DV` too was told that it had changed the document: three signatures of `DSS-2191-10.pdf` were refused at
the levels that permit signing. The other way round, `/DV` was let through whatever it held. An update could sign, and have the
field revert to the certification, to a third signature or to a text.

## Decision

1. **`/DV` goes with a signature where it is that signature**, the same reference or the same words as the field's own `/V`. Table 226 has it
   be "The default value to which the field reverts when a reset-form action is executed" and gives it the format of `/V`, so a reset
   leaves the field as it was signed. Any other value is no signing, and neither is a `/DV` on a widget that states no `/V`.
2. **The `/V` it goes with is a signature** (§12.7.5.5: "the field value ( V ), if present, shall be a signature dictionary"). An added
   signature field may leave the signature to its widget and state no `/V`. One that states any other value is no signing, though its
   widget holds a signature.
3. **A field that waited for its signature may gain what an added one may state**: that `/DV`, a `/DR` for what the seal draws (ADR 10379,
   point 7), and the empty entries of ADR 10595. It gains them; one that stood and differs is a change.
4. **A signature is the value of one field.** `/V` is inheritable, and a dictionary under the signed field with a `/T` of its own is a field
   (§12.7.4.2). Where that one states no value it would have the signature for its value, and a person who filled in nothing there would be
   shown to have. So a field above such a one is not signed by an update, with a `/DV` or without. A widget has no name and takes
   nothing by it; a field below that states its own value keeps it.

## Not chosen

*Admitting what only a `/DR` names.* Table 224 gives `/DR` to the form, and no table gives one to a field. It shows nothing, and an
object it alone names is one nobody looked at. An update that adds such an object stays refused.

*Letting a reset be the reader's own affair.* The reset is an operation of the document's own, and what it leaves in the field would be
what the update wrote and nobody signed by.

## Consequences

`DSS-2191-10.pdf` #0, #1 and #2 are permitted again at levels 2 and 3. A signed field whose `/DV` is anything else is newly refused; none of
the 53 held files compared has one, and point 4 moves no verdict among them.

Tests: `revision::tests::what_a_signature_brings::a_signed_field_may_revert_to_its_own_signature`,
`a_signed_field_that_reverts_to_anything_else_is_not_signing`, `a_new_signature_is_no_other_fields_default_value`,
`a_signed_field_names_what_its_seal_is_drawn_with`, `a_default_value_goes_with_no_value_but_a_signature`,
`a_signature_is_not_the_value_of_a_field_below`.

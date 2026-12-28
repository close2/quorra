# 10469 — What an update brings is said after any signature

Status: accepted. Session 3383. Findings 3382-C03 and C10. Clauses: ISO 32000-2 §12.8.2.2.2, §12.7.5.2.3. Amends ADRs 10434 and 10441.

## Context

A comparison finds that an update brought an action with an annotation, and that a check box or a radio button now shows another answer
than the form holds. Both were said only beside a certification that permits the change. After an ordinary signature, or a certification
that forbids it, the reader learned that an annotation was changed and not that it now runs something.

## Decision

The two sentences belong to what changed, so `viewer-core`'s `notes` says them right after the count of what changed, for every
signature that has such a comparison, whatever level it states or none. The report of a certification does not repeat them.

## Consequences

Each sentence and each bound of the search for earlier revisions has a test: `notes::tests::
an_action_and_a_button_shown_otherwise_are_said_whatever_the_signature_is`, `::a_declaration_not_followed_is_said_as_that`, and
`pdf-signature`'s `signature::earlier_tests`.

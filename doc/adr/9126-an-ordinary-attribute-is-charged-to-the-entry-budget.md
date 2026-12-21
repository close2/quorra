# 9126 — An ordinary attribute is charged to the entry budget, as a declaration is

Session 3116. Status: **accepted, built** (`pdf-signature`'s `xml.rs` `read_tree` and
`policy_rules/canonical_xml.rs` `attribute`; tests `pdf-signature` `tests/hostile_xml.rs`
`a_policys_attributes_are_charged_to_its_entries`, `a_trusted_lists_attributes_are_charged_to_its_entries`, and
`policy_rules::canonical_xml::tests::the_three_budgets_hold_at_their_bounds_and_refuse_past_them`). Review 2499's G08.
Context: ADR 6053, `CLAUDE.md` principle 3.

## The question

The XML reader charged every element and every namespace declaration to the caller's entry budget
before making it, and no ordinary attribute. Each attribute held is two strings and a slot, about 60
to 80 bytes of heap for five octets of input (`<a b="" c="" …>`), so a 32 MiB trusted list could hold
about half a gibibyte that the budget its comment describes never saw. The canonicaliser of a stored
policy (ADR 6053's sibling) kept an element's ordinary attributes the same way.

## The decision

Every attribute token is charged one entry before its value is unescaped, a declaration and an
ordinary attribute alike, in both readers; a prefixed attribute the reader drops is charged too,
since its value is made before it is dropped. The budgets keep their figures (4 096 for a policy and
a SAML assertion, 2^20 for a trusted list): every honest document of the corpus and the fixtures
reads under them with its attributes counted. The documentation of each budget now says elements and
attributes.

Plant: on the reader before the change, the policy of 8 192 attributes read and the trusted list of
2^20 − 1 attributes read, each to a later refusal that was not `TooManyEntries`.

## Cost

One decrement per attribute.

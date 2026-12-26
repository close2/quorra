# 10381 — Who signed a revocation list has four answers, and each key is asked once

Status: accepted. Session 3363. Findings 3362-C08 to C11. Standards: RFC 5280 sections 4.1, 5.1.1.3, 6.1.3 and 6.3.3; RFC 6960
section 4.2.2.2; RFC 3279 section 2.2.3; ETSI TS 119 172-4 REQ-4.5-01. Amends ADRs 10345, 10359 and 10360.

## Context

The applicability report shows what lists and responses state of the signer's certificate, and who stands behind each. Four cases
were told as another:

- a signature value no key can have made was "could not be checked", so a forged list still frightened (C08);
- a list by the authority's second key was left out as nobody's (C09);
- each copy of the issuer's certificate was asked again for each list (C10): copies times lists, both the file's to choose;
- a list whose issuer's key is not at hand was told as the issuer's statement (C11).

## Decision

1. **A value that is none is a no.** A signature of the wrong width, or with numbers out of the scheme's range, is nobody's, and so
   is one under an algorithm of another family than the key. An algorithm or a key this program does not know stays "not checked".
2. **Another key under the issuer's name is said as that**, `Assurance::StatedUnderTheName`: the authority's second key or anybody's
   who took the name. Nothing in the document decides between them.
3. **With no key of the issuer at hand, a list or response is `StatedUnchecked`.** The keys at hand are the anchors', those of the
   certificates the signature carries, and now those of the document's store. An indirect list is unchecked as well, since this
   report does not look for its signer's key.
4. **Each key is asked once, and at most eight that signed the certificate and eight that did not.** Where a key was left out, a list
   nobody signed is unchecked and not left out. What is checked grows with the certificates plus the lists.

## Consequences

No verdict moves: the validation path takes its answers from its own check (`from_list`, `authorised`). There, a response signed under
an algorithm the issuer's key cannot make now gives "not authorised" where it gave "does not verify that algorithm". A host that
matches on `Assurance` has one more case, and `applicability::Asked` one more field, `stored`.

More times in a report are marked as unchecked than were. The words say why it matters: whether the issuer made it is not known.

Fixtures: `tests/fixtures/two_keys_of_one_name/`.

Tests: `verdict::applicability::tests::a_statement_no_key_at_hand_can_have_signed_states_no_time`,
`a_list_by_another_key_of_the_issuers_name_is_reported_as_signed_under_the_name`,
`copies_of_the_issuers_certificate_multiply_no_signature_check`, `a_list_its_issuer_did_not_sign_states_no_time`.

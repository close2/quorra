# 10345 — A list its issuer did not sign states no time

> **Amended by ADRs 10359 and 10360**: a list whose signature could not be checked is reported as that, and an issuer is known by the signature its key verifies.

Status: accepted. Session 3352. Finding 3201-T13, the part left open. Standards: RFC 5280 section 6.3.3; ETSI TS 119 102-2.
Extends ADR 9706.

## Context

The report on a signature's applicability lists the times the document's material states about the signer's certificate: when
a revocation list was issued, when the certificate was revoked. ADR 9706 took an OCSP response only where an authorised
responder signed it. A revocation list was taken by its issuer's name alone, and anybody can put a list with that name into a
store, since the store is not signed.

## Decision

Where the report holds the key of the certificate's issuer, a list under that issuer's name is asked for its signature as the
validation path asks it: section 6.3.3 (f)'s `cRLSign` and (g)'s signature. A list that no such key signed states nothing.

Where the key is not at hand the list is still reported, as a statement of the list. An indirect list from another authority
is too: finding its signer is the validation path's work, and this report does not repeat it.

## Consequences

A forged list in the store no longer puts a revocation time into the report of a signature whose authority is known. No verdict
moves: the validation path has asked for the signature all along.

Test: `verdict::applicability::tests::a_list_its_issuer_did_not_sign_states_no_time`.

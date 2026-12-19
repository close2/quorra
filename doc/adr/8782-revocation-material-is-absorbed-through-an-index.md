# 8782 — Revocation material is absorbed through an index

Session 3073. Status: **accepted** and **built**. Context: ISO 32000-2 §12.8.3.3.2, §12.8.4.3;
RFC 5280 section 5.1, RFC 6960 section 4.2.1; review 2499 finding G05. Code:
`crates/pdf-signature/src/revocation.rs` (`Material::absorb`, `absorb_distinct`). Test:
`pdf-signature` `revocation::tests::absorbing_an_archive_asks_no_equality_of_lists_it_does_not_repeat`.

## Context

`cms_trust_beside` absorbs a signature's archived material into the document's on every validation,
and `absorb` dropped duplicates with `Vec::contains` over the derived `PartialEq`, so each archived
item was compared with every item held, each comparison as long as the encodings. A store of 1 024
lists of one length and issuer and an archive of 256 more asked 294 785 equalities per validation.

## Decision

Each item is filed under its signed bytes and signature value (`tbsCertList` and `signatureValue`,
`tbsResponseData` and `signature`); with the algorithm beside them they are the whole DER encoding.
The derived equality still decides, asked only of the items that share an entry, so what counts as a
duplicate is unchanged. Hashing reads each held item's bytes once per absorb, linear in what is held.

## Not done

Absorbing a signature's archive once per signature rather than once per validation, the finding's
second suggestion: with the index the per-validation absorb is linear, and the memo would add state
to `SecurityStore` for no change in order.

## Consequences

The fixture asks one equality, between the one repeated list and its twin.

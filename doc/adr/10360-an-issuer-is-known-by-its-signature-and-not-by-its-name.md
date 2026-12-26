# 10360 — An issuer is known by its signature and not by its name

Status: accepted. Session 3357. Finding 3356-C06. Standard: RFC 5280 section 6.1.3 (a)(1). Amends ADR 10345.

## Context

The applicability report holds a revocation list against the keys of the certificate's issuer. The issuer was any trust anchor
or carried certificate under the issuer's name. The certificates in a signature value are covered by no digest, so anybody
can add one of that name with a key of their own. Then "the issuer's key" was at hand, the genuine list was not signed by it,
and the list that revoked the certificate left the report.

## Decision

A certificate counts as the issuer only where its key verifies the certificate in question. One whose signature on it cannot be
computed does not count either.

## Consequences

Where no issuer is left, a list is reported by its name alone, as a statement of the list (ADR 10345). A planted certificate
changes nothing in the report. The cost is one signature check for each carried certificate of that name.

Test: `verdict::applicability::tests::a_planted_certificate_under_the_issuers_name_hides_no_list`.

# 8630 — The report's revocation times come from the lists section 6.3.3 (b) takes for the certificate

Session 3053. Status: **accepted**. Finding 2468-S08. Context: ETSI TS 119 172-4 REQ-4.5-01 d) ii) 4) and 5); RFC 5280 sections 5.2.5, 5.3.3, 6.3.3 (b) and (j); ADRs 4223, 4248; `crates/pdf-signature/src/verdict/applicability.rs` (`revocation_times`).

## What was wrong

`revocation_times` read only the lists whose issuer equals the certificate's and searched them by the distinguished name alone. A certificate revoked by an indirect list — which the verdict reports as revoked since ADR 4223 — had no revocation time in the report, and neither had one revoked by an entry naming its issuer by `issuerAltName` (ADR 4248). In the other direction, a list from the issuer whose issuing distribution point leaves the certificate out was reported as a statement about it.

## Decision

The report asks the validation path's own test: a list states something about the certificate where `revocation::interim_reasons` (section 6.3.3 (b) and (d), now `pub(crate)` and taking the issuer and the certificate's `Scope` rather than a whole `Subject`) takes it under some distribution point. The entries are searched with `entry_named` and every name of the issuer. A list whose scope will not read is kept where its issuer is the certificate's, reported as not searched, as before. The list's signature is not verified here, as it was not before: the times are `Assurance::StatedBy`, statements of the material, and the verdict is where verification decides.

## Tests

`verdict/applicability/tests.rs`: `an_indirect_lists_revocation_is_reported_with_its_time` (scoped fixtures: `leaf-named.der` under `root.crl` and `indirect.crl` reports the list and the revocation; `leaf-kept.der` under `authorities-only.crl` reports nothing) and `an_entry_naming_the_issuer_by_an_alternative_name_is_reported`. Both fail with the issuer filter and the DN-only search restored.

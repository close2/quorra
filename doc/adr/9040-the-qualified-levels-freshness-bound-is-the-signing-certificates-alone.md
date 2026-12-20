# 9040 — The qualified level's freshness bound is the signing certificate's alone

Session 3105. Status: **accepted, built** (`pdf-signature`'s `trust::PathInputs::target_revocation_issuance`,
the search's status loop and `anchor_revocation`; `verdict::level::determine`). Context: review 2388
finding Y09; ADRs 1085, 4005, 4059; `doc/questions/A1171`; ETSI TS 119 172-4 V1.2.1 REQ-4.2-03 c) ii)
and its NOTE 3.

## The question

`determine` set `PathInputs::revocation_issuance.fresh_after`, which RFC 5280 section 6.1.3's loop
applies to every certificate on the path. V1.2.1's REQ-4.2-03 c) ii) states the maximum freshness,
24 hours or zero by the applicability rules, for the signing certificate of the signature; V1.1.1's
c) ii) had no such qualifier, and V1.2.1's NOTE 3 recalls that TS 119 172-1's revocation constraints
may differ by certificate type. (ETSI's text is paraphrased, never quoted, under ADR 1085.) With a
listed root and an intermediate, the intermediate's yearly list was held to the signer's bound and
the signature read as not qualified though the constraints pass.

## The decision

`PathInputs` gains `target_revocation_issuance`: where stated, the issuance the target's material
must meet in place of `revocation_issuance`. The search uses it for `Subject::position == 0` and for
the pathless end-entity anchor; every other certificate keeps `revocation_issuance`, and the inner
search for a list issuer's path is not given it. `determine` states the rules' bound there and
nowhere else. A field rather than a scope flag inside `revocation::Issuance`, because `Issuance` is
also each status call's argument and knows no position.

The test is a three-certificate hierarchy issued for it with `openssl` 3.5
(`trust::tests::a_freshness_bound_for_the_signing_certificate_leaves_its_authoritys_crl_to_its_window`):
the signer's CRL issued after the instant, the authority's a month before it inside its window.

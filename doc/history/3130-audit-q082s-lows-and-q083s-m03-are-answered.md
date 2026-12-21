# 3130 — Audit Q082's lows and Q083's M03 are answered, from the back

2026-12-21, `pdf-viewer-lane5`, branch `round-3130` on `main` `6c8c7b458`. ADRs 9238 to 9240 (9241
to 9245 unused); no question. Lane 5, audit.

- **S09** (`pdf-pki`): `ReasonFlags::read` refuses a padding bit set past the unused-bit count as
  `X509Error::NotDistinguished(NotCanonical::BitStringUnusedBitSet)`, X.690 clause 11.2.1's name.
- **S05** (`viewer-host`): `RevocationLocations` counts the locations only an unverified indirect
  list's `authorityInfoAccess` names, and the fetch question no longer credits them to the
  certificates.
- **S06** (`pdf-signature`, `viewer-core`, ADR 9238): argued, not built. RFC 5280 section 6.3.3 (f)
  wants a list's issuer to reach the target's anchor, and an end-entity anchor ends no path, so the
  issuer stays bound by its key alone; every sentence reporting a status asked through it now says
  that its own certificate and status were not validated.
- **B07** (`confined-transport`, ADR 9239): the build stamp reads `pdf-font`'s `provider.rs` on every
  pipe and `pdf-script`'s `wire.rs` for the script worker and the viewer's protocol; a file can be a
  root, and a scratch-tree test holds what moves the stamp and what does not.
- **L02** (`pdf-model`): a rich media `/View` naming an undefined object is §7.3.10's null, so the
  first of `/Views` is taken. **L04**: `invoked_view`'s doc line back on `is_rich_media`.
  **L05**: the EPSG test holds 9814 and 9821 unbuilt and stated by no carried conversion.
- **L03, L06** (ledger, `doc/errata-read.md`, ADR 9240): §12.7.3's note says `/XFA` is read where
  K.1 says, its XML entity test replaced by K.1's notes test; the five agreed §13.7 errata are
  verdicted again by what they correct — all confirm — and cited in §13.7.2.1, .2.1, .2.2, .3.1 and
  .3.4's notes. Ledger statuses unchanged.
- **M03** (`pdf-font`): both T04 detectors accept a tail that opens with `return` or `endchar`.
  **M04 left open**: its fix needs `type1_glyphs_given.rs`, which lane 4's stacked branch changes.
- **Teaching**: re-read whole the signature walk's whole walk and stages 1 to 5 and the glyph walk's
  stage 2; stage 3 now says where the fetched locations come from and what the end-entity anchor's
  issuer leaves unvalidated; the rest stood. All seven stamped.

**Gates.** `final.sh` on the final source over the 9 crates changed and their reverse dependencies,
41 in all: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (12 445 of 12 445; audit-diff failed 0,
expected 0), rustdoc 0, conformance 0 without `records`, fuzz 0 (a public type changed), and with
`pdf-model` and `pdf-font` changed, `pdf-model`'s `corpus`, `raster_golden` and `drawn_while_read`
under `--profile gates` 0 each; the two stamps are equal. Then `records` alone, on this paragraph:
exit 0.

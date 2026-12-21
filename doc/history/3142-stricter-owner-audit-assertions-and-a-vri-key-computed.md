# 3142 — The owner's audit assertions reach their names, and a VRI key is computed

2026-12-21, `pdf-viewer-lane6`, `round-3142` on `main` (0a75eb617), an audit-queue round (lane 6). ADRs 9334 to 9337.
A2610's owner-audit sites made stricter, then Q068's 2317-C09 and 2319-G10 to G13.

- **A2610, each edit strictly stricter** ("a stricter assertion is not that"). `text_clip_pixels_spec_audit.rs`: the three
  samples are `assert_eq!` to (255, 0, 0, 255) and (255, 255, 255, 255), where `> 245`/`< 10` was (2311-T08).
  `need_appearances_all_visible_widgets_spec_audit.rs`: the `_is_retained` test pins one outcome, the untouched widget still
  without `/AP` and `/NeedAppearances true` (Table 224), where either arm passed. `silent_repairs_spec_audit.rs`:
  `repair_is_reported` names the row each repair must newly fail (section 5.1's for 13, 6.1.13's, 6.1.9's, 6.2.11.4.1's
  for both TrueType tests) where any new failure passed (2311-T09). All four passed at their stricter form.
- **A2610's (a) and (b).** `print_field_consumer_spec_audit.rs` keeps each `assert_ne!` and pins Table 383's Role, Checked
  and Desc, and Table 355's `/T`, on the answer (2314-T04). `extgstate_defaults_audit.rs`'s bands are derived:
  `< 1/510 + 80·79/(8·4095²)` (was 0.0021) and `> 0.01045 − 1/510` (was 0.005).
  `default_colour_spaces_audit.rs`'s four `< 40`/`> 215` bands are one level: red under that CalRGB is sRGB green exactly.
- **A2610's (c), not kept.** Round 3132's held patch pinned the outcome the program takes (a conversion, a refusal) where
  the owner's own comments admit two ("preserve the reader's marks or refuse"; "Refusing invalid input is allowed").
  That moves an expected value to the program, so both hunks were dropped. No stricter assertion failed, so no Q2642.
- **C09 (ADR 9334).** The predefined `CMap` memos answer a name the index lacks before the memo is touched, keyed by the
  index's `&'static str` names. The test fails on `main`.
- **G10 (ADR 9335).** `Purpose::DocumentSigning`: a target `keyUsage` with neither `digitalSignature` nor `nonRepudiation`
  is `KeyUsageForbidsDocumentSigning`. `Signature::trust` and the report's `trust_as_of` state it. Witness: a P-256 pair
  issued for the test.
- **G11, G12 (ADR 9336).** `vri_key` hashes the whole `/Contents` string, padding included. That is Table 261's footnote a,
  which `doc/md` dropped (read from the printed page). `Vri::names` attributes a VRI, and the report names the signature or
  says the key is unmatched or mis-cased. The two run-on literals are joined. The test fails on `main`.
- **G13 (ADR 9337), argued.** EN 319 102-1 clause 5.2.2.1's NOTE puts level checks in 5.2.8 under a policy. EN 319 142-1
  is not held. `doc/todo/77` item 5 carries the level.
- Ledger: §12.8.4.3 stays `implemented`; its note now says the key is computed, and the VRI witness joins its tests.
- Teaching: I re-read `how-a-signature-is-verified.md` whole (its whole walk and Stages 1 to 5) and stamped each. Stage 3
  gained the document-signing purpose and Stage 5 the VRI attribution; the rest stand as written.
- Queue: 2311-T08 and T09 FIXED r3110+r3142; 2314-T04 PARTLY; 2317-C09, 2319-G10, G11 and G12 FIXED; G13 ARGUED.

**Gates.** `final.sh` ran once on the final source, and its start and end stamps match (`0a75eb617f3f` + `9aaada8e5a9c`):
fmt 0; clippy `-D warnings --all-targets` over the 35 crates 0; worker bins 0; Windows lint 0; nextest
`--lib --bins --tests` 0 (11702 run, 11702 passed, 90 skipped); rustdoc `-D warnings --document-private-items` 0;
conformance without `records` 0; `fuzz` `cargo check --bins` 0; pdf-model `corpus` 0; `raster_golden` 0 (held 974, moved 0);
`drawn_while_read` 0; `audit-diff` 0 (failed 0, expected 0, so `expected-failures-current.json` is unchanged).
After this paragraph was written, the `records` test ran alone: 0.

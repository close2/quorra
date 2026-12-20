# 3105 — Signature binding findings, and the pump's one budget

2026-12-20, `pdf-viewer-lane6`, branch `round-3105` on `main` `bc16cdb7d`. ADRs 9038 to 9041 (9042
to 9045 unused); no question. Lane 6, audit queue § Q059: 2387-Y31, 2387-Y33, 2388-Y09, 2387-Y04.

- **Y31, confirmed then fixed** (ADR 9038). A hand-built file with `(%%EOF\n)` after the signature
  dictionary and the range ending inside it answered `AtAnEndOfFileMarker`, so `Binding::of_range`
  found nothing unbound. `Signature::signed_end` now also asks, for a range leaving a tail, that a
  section of the file's `xref::sections` chain begin between the signature value and the marker
  (§7.5.6, §12.8.1); otherwise `Elsewhere`, and the verdict says `StopsInsideARevision`. Fixed in
  `signed_end` rather than in `viewer-core`'s comparison refusals, which every caller would miss.
- **Y33, held, fixed** (ADR 9039). `timestamp::Link::vouches_for` (imprint `Unchanged`, range names
  every byte to the signature's end) and `established_for`; `covers` now requires the gapless range;
  `establish` asks each earlier token at the nearest later link that vouches for it;
  `notes::established_over` takes `established_for`. Left: `applicability::document_timestamps`.
- **Y09, held, fixed** (ADR 9040). `PathInputs::target_revocation_issuance`, used for position 0
  and the pathless anchor only, not passed to the list issuer's inner search; `level::determine`
  sets the rules' freshness there. ETSI paraphrased (ADR 1085), not quoted as the brief asked.
  Test hierarchy of three minted with `openssl` 3.5 (`trust::tests::freshness`).
- **Y04, held, fixed** (ADR 9041). `Pump::new` takes the budget and charges every stage's output;
  `Pumped::TooLarge`; callers pass `max_stream_len`; the reader reports `ContentIssue::TooLarge`
  (part named for `/Contents`, none for the other four), `decoded_prefix` returns its refusal;
  `pdf-archive-convert`'s `drawn_in_part` reads `TooLarge` as the document's bound (`None`).
- **Tests** (each failing before its fix): `an_end_of_file_marker_inside_a_string_does_not_end_the_signed_revision`,
  `a_later_timestamp_whose_imprint_is_not_its_ranges_establishes_nothing_about_the_earlier`,
  `a_range_names_every_byte_before_an_end_only_without_a_gap`,
  `a_freshness_bound_for_the_signing_certificate_leaves_its_authoritys_crl_to_its_window`,
  `a_pumped_chain_whose_last_stage_emits_nothing_is_refused_at_the_chains_bound` (`pdf-syntax`) and
  `a_windowed_part_whose_last_stage_emits_nothing_is_refused_at_the_chains_bound` (`pdf-model`).
- **Ledger**: §12.8.1, §12.8.5.3 and §7.3.8.2 each gain a test, statuses unchanged (`implemented`).
- **Teaching**: re-read whole the page walk's stages 1 to 3 and the signature walk's whole walk and
  stages 1 to 5. Page stage 3 now says the pump's whole-chain bound; signature stage 1 says
  `signed_end`'s section test, stage 3 says which document timestamp vouches; the rest stand. Stamped.
- Queue marked FIXED r3105 for all four; `expected-failures-current.json` was empty and stays so.

**Gates.** `final.sh` on the final source over `pdf-syntax` and its 37 reverse dependencies, 3871 s,
stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (12 129 of 12 129; audit-diff failed
0, expected 0), rustdoc 0, conformance 0 without `records`, fuzz 0, corpus 0, raster_golden 0,
drawn_while_read 0. A first run had stopped at clippy on `pdf-archive-convert`'s missing `TooLarge`
arm, fixed above. Then `records` alone, on this paragraph: exit 0.

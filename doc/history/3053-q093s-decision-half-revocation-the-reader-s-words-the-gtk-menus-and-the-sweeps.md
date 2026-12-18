# 3053 — Q093's decision half: revocation, the reader's words, the GTK menus and the sweeps

2026-12-18, `pdf-viewer-lane5`, branch `round-3053` on `main` `be54f9c13`. ADRs 8629 to 8636; no Q.
Lane 5, the second audit lane, Q093 from the back. Each finding was re-read on `main` and held; each fix's test fails without it.

- **2468-S07** (ADR 8629): a delta CRL is said as one — `Undetermined::DeltaNotApplied` where it would answer, and
  `TimeKind::DeltaListSetAside` in the signer's report where the complete list answered; the verdict is unchanged (ADR 4249).
  New fixtures `pdf-signature/tests/fixtures/delta_revocation/` (generator kept). `delta_tests.rs`, `a_delta_list_is_reported_as_set_aside`.
- **2468-S08** (ADR 8630): `revocation_times` takes the lists section 6.3.3 (b) takes (`interim_reasons`, now `pub(crate)` over an
  issuer and a `Scope`) and searches with every issuer name: an indirect list's revocation and an `issuerAltName` entry are reported,
  a list scoped away from the certificate is not. Two tests; both fail with the old filter.
- **2468-S10** (test only): the OCSP request's `CertID` is asserted against RFC 6960 section 4.1.1's inputs sliced from the fixtures'
  DER, SHA-1 anchored by the "abc" known answer; OpenSSL's request is a second test, as evidence.
- **2470-V10** (ADR 8633): the author's name is one line — control characters and U+2028/2029 become spaces, from the dialogue and
  the command line. `a_name_with_a_line_break_is_one_line`.
- **2470-V13** (ADR 8634): a panicked read ahead is said (`loading::read_ahead_stopped`) by the toolkit windows and by `quorra`;
  `land`'s comment states that a release build aborts there, as at every panic. `a_read_ahead_that_stopped_is_said_by_its_page`.
- **2473-W06** (ADR 8632): measured under Xvfb, the bar cost 46 ms to build and 49 ms of first frame (178 vs 129 ms, medians of
  25); it is now packed empty and furnished at the first frame on the screen, or when the pointer reaches the header first.
  `the_command_menus_are_furnished_once_page_one_is_up`. `launch_path` does not start this window and was not run.
- **2473-W08** (ADR 8635): `viewer_host::printing::not_to_print` is the one sentence for a page the core gives no print page; GTK,
  the spool and now Qt say it. `a_page_with_no_print_page_is_said_with_its_reason`.
- **2474-G07** (ADR 8636, answered): the eight imports agree with `quorra.h`; wiring them is the Windows lane's, after 2396-I01.
- **2474-G08** (ADR 8631): the unsafe sweep enters a renamed dependency by its package and says any key the lock does not list.
- **2474-G09** (test only): the fuzz target again requires an indirect list's entries before any `certificateIssuer` to be found
  under the list issuer; `an_indirect_lists_entries_before_any_certificate_issuer_are_the_list_issuers` pins the library half.
- **Public types**: `Undetermined` (`non_exhaustive`) and `TimeKind` (exhaustive; its one outside match, viewer-core's, gained the arm)
  gained a variant each; `CertificateList::is_delta` is new. No owner audit file was edited. Ledger: no row moved.
- **Left of Q093**: 2470-V08, 2473-W04, W10 and 2474-G06, the comment and count round; none needed a decision here.

**Gates.** `final.sh` on the final source (the `stamp=` lines at its start and end are equal): fmt exit 0, clippy `-D warnings --all-targets` over the reverse-dependency `-p` set exit 0, worker bins exit 0, Windows lint exit 0, nextest `--lib --bins --tests` exit 100 with 10761 run, 10760 passed, 1 failed (`conformance::records every_record_since_the_rule_states_its_gates`, which named this record's own Gates paragraph, then a placeholder), audit-diff against the empty `expected-failures-current.json` exit 0 with that one failure the only difference, rustdoc `-D warnings --document-private-items` exit 0, conformance exit 100 for the same test alone, fuzz `cargo check --bins` exit 0. This paragraph was written after the run, so conformance alone was rerun on the record: exit 0, 562 tests passed.

# 3117 — The signatures' `preserve` records each signature, and a rebuilt structure refuses an undecrypted stream by name

2026-12-21, `pdf-viewer-lane4`, `round-3117` off `main` (6d0ed4587) with rounds 3108 (fe0bd250a) and 3113 (4889dbf8e)
cherry-picked, neither conflicting. ADRs 9134 and 9135 (9136 to 9141 unused); no question.

- **The signatures' `record`** (ADR 9134). A `preserve` at `file-structure/document-signature-states-no-digest` takes
  `signature-assertion` as a `discard` does, at every target, and the row is read at every target; `history` writes one
  `xmpMM:History` entry of the report's per-signature sentences, `page` a statement section of its own, one entry per
  signature (holder, kind, `/Name`, `/M`, `/Reason`, `DocMDP`, and coverage, integrity and authenticity over the source),
  both only where the removal is carried out. `attach-source = true` at the row is refused by name; the encryption's
  claim stays its own row's. `Listed` gains `signature_records`; a stated-loss refusal now names each loss it lists.
- **Tests.** `every_loss_stated`: `keep-everything` at part 4 over a signed form writes the page entry and the history;
  `record = ["report"]` writes neither, `["report", "history"]` the history alone. `config.rs`: the row reads, grants and
  is kept at 2b, 4 and 4f, and refuses `attach-source`. `profiles.rs`'s signature test lists the three profiles stating
  the `preserve` among those granting the loss.
- **Witnesses** (`quorra-transform archive --profile keep-everything`, dev build of this source; every one was refused
  before, the loss unauthorised): `signed_verified` and `issue16553` at 2b and 4, `bug854315`, `issue17069` at 4,
  `Orellana2022` at 2b and 4 now exit 0, all eight outputs veraPDF-compliant and carrying the history entry; the other
  signed witnesses still stop at other sites (fonts, `NeedsRendering`, unbuilt `preserve`s).
- **`archive_corpus`** (gates workers rebuilt before each arm; before on the cherry-picked source with this round's
  changes set aside): both exit 0. Every changed line is a signed source that was `unauthorised` on `signature-assertion`:
  `state-every-loss` converts 5 more pdf.js and 1 more corpora file at 2b, 7 and 1 at 4; `no-data-loss` 3 and 2 at 2b,
  5 and 2 at 4. `poppler-395-0-fuzzed.pdf` moves from that refusal to an output that fails
  `conformance/adheres-to-the-base-standard`, `fonts/font-programs-embedded` and `fonts/simple-font-states-its-widths`
  (both profiles, both parts), and `preEnc_20141025_105451.pdf` leaves the embedded-file `not-built-yet` lists.
- **The recovered-structure rebuild** (ADR 9135): `recovered::rebuild` answers `Rebuilt::Undecrypted`, and `run_pass`
  refuses the source with stage 3's `declined_undecrypted`, nothing written and nothing decided. Test:
  `recovered::a_rebuilt_structure_reaching_a_stream_whose_decryption_failed_is_refused_by_name`, at every target.
- **Teaching.** `how-a-document-becomes-pdfa.md`: Stages 1, 2 and 5 re-read whole against `lib.rs` and the files beside
  it — all three hold as written apart from what this round changed, now added (the signature row's `preserve`, the
  rebuild's refusal and the stated-loss refusal's four losses, the history entry); Stages 3 and 4 and The whole walk
  re-read whole too, 3 and the walk corrected (the statement's signature entries, the rebuild's edge), 4 unchanged.
  All six stamped. `doc/todo/66` and `doc/pdf-a-mitigations.md` rewritten as *what is*.
- Ledger: §12.8.1 and §7.6.2 stay `implemented`, unchanged. No owner audit file edited. Left: the signatures'
  `attach-source`; `permissions-dictionary-keys`' `preserve`; Q2608.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies, at 622a98ad9 (stamp `4c12f25cdbb60186`
at start and end): fmt 0, clippy 0, bins 0, windows 0, nextest 0 (3806 passed, 45 skipped), audit 0 (failed 0, expected
0, the manifest unchanged), doc 0, conf 0, fuzz 0. After this paragraph `cargo nextest run -p conformance --test
records` ran alone.

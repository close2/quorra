# 3113 — A stream whose decryption failed refuses the conversion by name

2026-12-20, `pdf-viewer-lane4`, `round-3113` stacked on `round-3108` (fe0bd250a), a normal round (lane 4). ADR 9102
(9103 to 9109 unused); no question.

- **Found where.** `auth-event-ef-open.pdf` (pdf.js) protects its embedded file with a crypt filter stating
  `/AuthEvent /EFOpen`, so it opens without a password and the reader holds that stream empty. At 4f every shipped
  profile keeps the attachment, `pdf_syntax::serialize` refuses the stream as `SerializeError::Undecrypted`, and
  `rewrite::convert` mapped every serializer error to `Refusal::Assembly`: exit 2, a file the program could not write.
- **Built** (ADR 9102): `rewrite::convert` answers `Serialized::File` or `Serialized::Undecrypted` (the source object
  the slot stands for); stage 3 turns the second into `Written::Refused` with a `Declined` naming the object and
  §7.6.2, and, where `Document::key_withheld` names a credential, that the `EFOpen` filter withheld the key and which
  password supplies it. No profile word answers it: the bytes are not in the process. Tests: the hand-built fixtures of
  `tests/encrypted_sources.rs` (RC4, and clear, page stream naming an undefined crypt filter) now assert one refusal
  naming object 4 0, no output and nothing in the sink; `tests/archive/recovered.rs` converts the pdf.js file at 4f
  under `as-shown` and asserts one refusal naming object 8 0 and `/AuthEvent /EFOpen`.
- **Before and after** (`quorra-transform archive --in-process --to 4f`, the lane's release binary from `round-3108`
  then from this source): under `keep-everything` and `as-shown` both exited 2 with `error: object 15 of the output is
  source 0's object 8 0, a stream §7.6's decryption refused, so it holds no data to write`; both now exit 4, no file,
  one `refused:` line naming the source's object 8 0, `/AuthEvent /EFOpen` and §7.6.4.1's password, and the
  conversion's per-requirement report beneath it.
- **The signature rows' `record`: not built.** The work showed three pieces, now in `doc/todo/66`: the loss taken at
  every target, a history entry through `Recording`, and a page that must be a statement section of its own, since
  most signed sources never fail the part-2-only row. Every shipped profile stating the `preserve` names `page`, so
  nothing moves until the page is built, and two of those profiles are swept by the archive corpus walk; the round
  set the half-built config and history aside rather than leave the word read and not carried out.
- Ledger: §7.6.2 and §7.6.6 stay `implemented`, unchanged. `doc/todo/66` and `doc/pdf-a-mitigations.md` rewritten as
  *what is*. Teaching: `how-a-document-becomes-pdfa.md` Stage 3 and The whole walk re-read whole and corrected (the
  serializer's refusal and its edge to the refusal), Stage 4 re-read whole, unchanged; all three stamped. Stages 1, 2
  and 5 rest on `lib.rs` too and were not re-read: stale. No owner audit file edited. Left: the signature rows'
  `record`; the recovered-structure rebuild still answers an undecrypted stream with `Refusal::Assembly`; Q2608.

**Gates.** `final.sh` over `pdf-archive-convert` and round 3108's 14 crates, at fe0bd250a (stamp `d332417640df5bdd` at
start and end): fmt 0, clippy 0, bins 0, windows 0, nextest 0 (3802 passed, 45 skipped), audit 0 (failed 0, expected
0, the manifest unchanged), doc 0, conf 100, fuzz 0. Conformance failed one test of 563, the teaching stamp check, on
40 stages: 37 of other walks from the stacked base, and this walk's Stages 1, 2 and 5 above. The branch was not
brought to `main`: it is stacked on `round-3108`, which the orchestrator rebases. After this paragraph,
`cargo nextest run -p conformance --test records` ran alone: it fails only on the base's 3092 record, 44 lines.

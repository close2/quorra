# 3103 — An `EFOpen` attachment asks for its key when it is reached

2026-12-20, `pdf-viewer-lane6`, `round-3103` on `main` (82cab6873), an audit-queue round (lane 6). ADRs 9022, 9024.

- **P06 held** (review 2334): no commit named `EFOpen` in viewer-core; history 2354 left it to fix group C.
- **Built (ADR 9022).** `pdf_syntax::Document::key_withheld` names the credential a keyless open went without
  (`Credential::Password` / `Recipient`); `Encryption`'s `authenticated: bool` became `withheld: Option<Credential>`.
  `viewer::authorizing::deliver` is the one route every embedded-file hand-over takes (`Command::Extract`, a URI's
  `ef`, the restriction's `yes`, an annotation click): a stream refused as `DecryptionFailed` in a document whose key
  was withheld is held on the `Open`, and `Event::PasswordRequired` (or `RecipientRequired`) is raised about the open
  document's own name, one prompt for every file held. The retry is the existing one, `Command::Open` under that name
  with the bytes and the password: the same bytes (compared first) are read again with it, the document is replaced
  by that reading, and each held file is found again by its route and handed over. A wrong password asks again; an
  `Open` without a password is a reopen. No protocol, header or host change.
- **Tests** (`viewer-core/tests/embedded_file_authorization.rs`, 6), on a fixture built in the test: a revision 6
  file from `serialize_encrypted`, its `/O /U /OE /UE /Perms` and the attachment's ciphertext moved into a file whose
  `/StmF /StrF` are `Identity` and whose `/EFF` is `AESV3` with `/AuthEvent /EFOpen` (Algorithm 1.A mixes no object
  number in). Save asks, wrong asks again, right hands over without reopening, next save asks nothing; owner password;
  click; reopen; other bytes refused; the fixture withholds the key.
- **H08 + C02 taken (ADR 9024).** `knockout_on_backdrop` makes its three scratches once per group and restores only
  the rows an element touched, which `blend::knockout_average` now reports; exact by the skip's own condition.
  `render-cpu/examples/knockout_elements` (500 elements of 10×10 at 1600×1000, Normal and Multiply): same digests
  before and after; callgrind 42.85 G → 24.72 G instructions (load ≈ 95 made wall time noise: the same binary swung
  tenfold). A row-at-a-time pre-check counted 49.81 G and was dropped. `group_cost::walk` charges a non-isolated
  knockout group `elements × band` more (× 2 under a non-Normal mode); the census was not rerun (no corpus cache here).
- Ledger: §7.6.6 stays `implemented`, its note, code and tests gain the authorization at the event; §11.4.6 and
  §11.4.8 stay `implemented`. Queue: P06, H08, C02 marked FIXED r3103.
- Left: the media routes (a rendition's embedded clip, a movie poster), a collection container's file, §12.3.5.1's
  initial document and the files panel's preview pictures do not take the route; a host asks about a tab other than
  its first document only where `viewer_host::may_ask_about` accounts for it.
- Teaching: re-read whole and stamped 14 stages — the page walk's 1, 6, 7 and whole (each gained a sentence: the keyless
  open and `key_withheld`, the knockout scratches made once, `authorizing.rs`'s answer to `Command::Open`); the form
  walk's 2, 3, 6 and whole, the signature walk's 5 and the text walk's 2, 3, 4, 5 and whole stand as written.

**Gates.** `final.sh` on the final source (the stamp held, start and end alike, `82cab6873ddf` + `80820bfd3233`), one
run: fmt 0, clippy `-D warnings --all-targets` over the 42 crates 0, worker bins 0, Windows lint 0, nextest
`--lib --bins --tests` 0 (12874 run, 12874 passed, 93 skipped), rustdoc `-D warnings --document-private-items` 0,
conformance without `records` 0, `fuzz` `cargo check --bins` 0, pdf-model `corpus` 0, `raster_golden` 0 (no
regeneration), `drawn_while_read` 0, `audit-diff` 0 (failed 0, expected 0; `expected-failures-current.json` unchanged).
The `records` test, run alone after this paragraph: 0.

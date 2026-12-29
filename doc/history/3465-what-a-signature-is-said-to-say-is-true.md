# 3465 — What a signature is said to say is true

2026-12-28, `pdf-viewer-lane4`, `round-3465` at `d1da54377`.

- **3460-F1, F2, F5.** Where the word *valid* is said, the same sentence says what became of the document after the bytes the signature
  covers. "The document has not changed since it was signed" stands only where nothing was appended. ADR 11110.
- **3460-F3, F4.** The signer is the one the certificate names and the time is the signature's; `/Name` and `/M` are used where the
  signature states none, and a `/Name` that differs is told. ADR 11111.
- **3460-F6.** A document time stamp is introduced as one and is asked for no verdict. ADR 11113.
- **3455-C01 to C07, C09.** The rule of ADR 10499 is mended: an object is at its entry only where its first digit is, and only by an entry that
  every program reads alike. ADR 11112. C08's missing tests are there but for two.
- **Left.** Two of C08's tests, the signer's name in `pdf-archive-convert`'s report, 3460-F7 and F8, and the second groups of reviews 3446
  and 3434, which were not started.
- **Question.** None. Q2949 and ADRs 11114 to 11117 are unused.

**Gates.** On this worktree: the tests of `pdf-syntax`, `pdf-signature` and `viewer-core` whole 2831 passed; the tests about signatures in
`pdf-archive-convert` and `viewer-host` 36 passed; clippy of the three crates with `--all-targets` exit 0; rustdoc of the three
exit 0; `cargo fmt --check` exit 0; `conformance` whole 612 passed, after a first run that failed on two quotations without
a clause and on the teaching stamps. The new tests were red before the mend, but for one that holds a guard no test held. No walk, no
census over signed files, no counted row, no Windows lint and no `pdf-model` test ran.

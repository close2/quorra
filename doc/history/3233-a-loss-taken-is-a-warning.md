# 3233 — A loss an archive takes is a warning, and four more answers of the owner are built

2026-12-23, `pdf-viewer-lane5`, `round-3233` at `ea7ccbbac`. ADRs 9813 to 9818. A2666, A2645, A2637, A2654 and A2659, from a draft.

- **A2666.** An archive that took a named loss exits 3 with each loss on standard error; `--quiet-warnings` makes it 0 and `--strict`
  2. A loss taken inside a drawn PDF counts. No script, CI file, C function or window reads the status; one test helper did (ADR 9813).
- **A2645.** A `/Lang` that fails only by bytes Table D.3 leaves undefined is written as its tag, at no loss (ADR 9814).
- **A2637.** A damaged program of a font no page shows leaves its descriptor at `unshown-damaged-program`. A font of a field's `/DA`
  or of `/DR` keeps its program. The witness `498264` also needed its encoding written without a program to prove it by (ADR 9815).
- **A2654.** Each page a removed transfer function reaches is drawn both ways and told in the report and the history. `evidence`
  beside a remedy that keeps no function is refused by name, so nobody waits for a drawing that is not made (ADR 9817).
- **A2659.** A profile ISO 19005 refuses becomes the page's default colour space and nothing moves; one no such space may name is
  replaced at `destination-profile-replaced`, `state-every-loss` included. A `DefaultCMYK` takes overprint mode 1 with it (ADR 9816).
- **An empty history costs no conversion.** The five rewrites that record an entry are made where the packet takes none, and the
  report names each as absent from it; `hidden-on-hover` is one of them now (ADR 9818).
- **What the draft had wrong.** The history of a moved profile was never written: nothing asked for the packet. A replaced
  profile refused a 4f document with no `/ModDate`; it converts without the file. Of 2233 tests seven failed: four
  were the draft's own, and three older ones asserted what the answers change.
- **Witnesses.** `498264` converts under `at-least-a-scan` and `state-every-loss`, 2b and 4. `435321` was convertible already: its
  pages are photographed, and the font leaves with them. `6-2-3-t03-fail-a`, both of them, convert under every profile with no
  pixel moved at 72 dpi. `issue6931_reduced.pdf` states no date, so Table 45 refuses it at 4f; given one, 37674 of its 484704
  pixels change without the function. veraPDF passes every output.
- **Against the base.** 4485 documents, eight profiles, 2b and 4: no conversion lost, 42 gained, over four documents; at 2a and
  4f, three arms, none lost and five gained. veraPDF passes the 111 outputs of the documents that changed.
- **Cost.** A clean page: 254.9 to 255.3 million instructions, `tracemonkey` 1391 to 1392. The two drawings: 1600 million for one page.
- **Left.** An entry written into an empty history. `evidence` beside `discard`. `state-every-loss` stops at a forbidden annotation
  no page can carry, and at one ink with two definitions. A date for a file kept from a document that states none.

**Gates.** On the final source: fmt, clippy, bins, the Windows lint, nextest (5259 passed over 16 crates), rustdoc and fuzz exit 0;
`archive_corpus` and `pdf-archive-convert`'s `pdf_ua_claim` walk exit 0. `pdf-transform`'s `pdf_ua_claim` was not run: that
crate changed by one comment. Conformance exits 100: 590 of 591, the one being teaching stages of five other walks that were
stale before this round; the PDF/A walk's stages are re-read and stamped.

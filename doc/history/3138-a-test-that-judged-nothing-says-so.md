# 3138 — A test that judged nothing says so

2026-12-21, `pdf-viewer-lane6`, branch `round-3138` on `main` `04b25a283`. ADR 9302 (9303 to 9309
unused); no question. Lane 6. Review 2314's lows D01, D03, D04, T03, T05 to T11, each checked first.

- **D01, T06 held; corrected.** RFC 5280 §4.2.1.10's two sentences are quoted as written ("at a
  particular host"; "For URIs, the constraint applies to the host part of the name."). StandardEncoding's
  0xE9 is Oslash (Table D.2, octal 351), in `pdf-archive-convert`'s `truetype_cmap.rs`.
- **D03 held at three sites, stale at one.** `xmp.rs` cites ISO 16684-1 §7.1, which `doc/md` holds;
  0.25 of 255 is 63.75, which rounds to the image's 0x40; `issue2931.pdf`'s codes are "ACI" with
  their CMap entries named. EPSG method 1125 is built (`a8796936a`), so its refusal premise is gone.
- **D04 is a census** (ADR 9302 § D04): the families, by crate, and what each needs; none fetched.
- **T03 held.** `substituted.rs`'s tautology is gone; the trust test is named for the cycle it
  shows, and its comment matches the fixture; the govdocs witnesses name their first substituted
  page's words, where `contains("")` held always.
- **T05 held, and is one construction (ADR 9302).** A tracked input's absence fails, naming the
  submodule; a machine input CI installs on Linux is required there and ignored elsewhere; any
  other is `#[ignore]` and fails when asked. About ninety-five sites in eleven crates. Left:
  `split.rs`'s `what_a_piece_does_not_carry_is_named`, whose fixture states none of the entries,
  and `jpeg2000.rs`'s OpenJPEG skip, which the merge's `t2-jpeg2000` line runs un-ignored.
- **T07, T08 held; each value now says it is a choice**, citing its ADR where one exists (1578,
  5877, 1617, 3301, 3237). `integer_reals.rs` spells its real past the bound within §7.3.3's grammar.
- **T09 held at six sites.** The corpus counts say they are census counts, with the command; the
  Micronesia azimuth band is 2e-6, derived from the example's nine printed places through the
  denominator's cancellation, where it was 1e-5; `type1c`'s tenth says what it catches. The
  geospatial 45.1 band is gone (`548461123`); `script_corpus` and `gwg_output_suite` were argued.
- **T10 held.** `render_real_pdf.rs` judges six probes its content stream derives (§8.3.2.3, §8.5.3.2,
  §8.5.4, Table 51's butt cap); the three-renderer triangulation stays as corroboration.
- **T11 held.** The column shows pages 2 and 3 of 3.
- **Left.** T04 and T09's two `*_audit.rs` sites are in the owner's files. A2610, which reached
  `main` during this round, lets a round make such an assertion stricter; they are the next round's
  first change. `shadings.rs:944` joins 2308's corner-table group.
- **Teaching walks re-read whole and stamped:** `how-a-document-becomes-pdfa` Stage 5 and the whole
  walk, `how-a-signature-is-verified` Stage 1, `how-a-glyph-reaches-the-screen` Stages 1 and 2; no
  claim rested on what changed.

**Gates.** `final.sh` over the eleven crates changed and every reverse dependency (35 packages), on
`main` `0a75eb617`, the stamp equal at start and end: fmt 0, clippy 0, bins 0, Windows lint 0, nextest
0 (11691 passed, 98 skipped), rustdoc 0, conformance 0 without `records` (563 of 563), fuzz 0. Audit
difference `failed 0, expected 0`; the manifest is empty, so no edit. Then `records` alone: exit 0.

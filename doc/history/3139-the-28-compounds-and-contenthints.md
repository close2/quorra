# 3139 — The 28 compounds quoted in the conversion's spelling, and `content-hints`

2026-12-21, `pdf-viewer-lane3`, branch `round-3139` stacked on `round-3136`. ADR 9310 (9311 to 9317
unused). Lane 3, `doc/todo/48`'s step 4 closed.

- **The 28 doc comments** `doc/errata-read.md` listed (ADR 9286) quote the PDF's spelling now: `non-isolated`
  (8), `marked-content` (3), `Courier-BoldOblique` (3), `implementation-dependent` (2), `white-preserving` (2),
  `pre-blending` (2), and one each of `cross-reference`, `Encryption-related`, `White-space`, `CIE-based`,
  `case-insensitive`, `non-viable`, `self-describing`, `submit-form`. Each word was looked up in the extraction of
  ISO 32000-2: the compound's hyphen stands inside a line wherever the word recurs, and `Courier-BoldOblique` is
  Issue #384's. A quotation that changed still passes the quotation gate, whose space-free attempt drops a
  hyphen between letters (ADR 9286).
- **`contenthints`** (two sites, `PadesDeparture::ContentHints`): §12.8.3.4.3 (i) sets the word across a line
  break, `content-` then `hints`, and the PDF writes it nowhere else. It is read as `content-hints` because
  the list's other three attributes are hyphenated compounds, and the comment says it is a choice the PDF does not
  settle (ADR 9310). `doc/errata-read.md` records it; its owed lines are gone and `doc/todo/48` no longer
  lists the 28 as left.
- **The sweep was rerun** on the edited tree: 87, 2, 31 and 34 spans, the same as before. It compares the
  extraction with `doc/md/` and never reads this tree's comments, so no count can fall by an edit here.
- **Teaching stages re-read whole and stamped**: `how-a-signature-is-verified.md` stages 1 to 5 and the whole walk;
  `how-a-glyph-reaches-the-screen.md` stages 1, 2, 3, 5 and the whole walk; `how-a-page-lands-on-the-screen.md`
  stages 1, 2, 3, 4, 6 and the whole walk; `how-a-form-field-is-filled.md` stage 5. None quotes a spelling that
  changed, so no stage's text changed.
- **Not at `main`**: the branch is stacked on `round-3136`, which is stacked on `round-3129`; the orchestrator
  rebases it when they land.

**Gates.** `final.sh` on the final source (not at `main`; the stack under it has not landed), over the nine crates
edited and every reverse dependency (42 crates), `conformance` and the fuzz check: fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 0 (12838 run, 12838 passed, 92 skipped; audit-diff failed 0, expected 0), rustdoc 0, conformance 0
without `records`, fuzz 0. The two stamps are equal. Then `records` alone, on this paragraph: exit 0.

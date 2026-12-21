# 3136 — The disagreement sweep, and the hyphen the quotation gate required lost

2026-12-21, `pdf-viewer-lane3`, branch `round-3136` stacked on `round-3129` (`2475cd960`). ADR 9286
(9287 to 9293 unused); question Q2636. Lane 3, `doc/todo/48`'s step 4.

- **Q2636 filed first**: `miri (pdf-syntax)`'s last healthy run (22 min 7 s) is past half its 30-minute
  ceiling and the job is expected at about 24¾ with the deflate tests back, so ADR 6061's rule and the
  ceiling disagree. Recommended: raise it to 50 minutes; the split and the further trim are priced
  beside it. `ci.yml` is unchanged.
- **The sweep is built** (ADR 9286): `tools/pdf-retrieve/examples/disagreement_sweep.rs` reads every
  page once, cuts its extraction and `doc/md/` at the 945 numbered headings both share, compares each
  pair of pieces word by word and gives every differing span one shape. About 20 s. It re-finds all
  three witnesses `48` recorded without being pointed at them. A hyphen at a line break is judged by
  how the extraction spells the word inside a line elsewhere: 87 compounds the conversion lost, 2
  breaks it was right to take out, 31 undecided. The table by shape and the `doc/md/` findings (minus
  signs lost inside a line under §8.9.4, §10.4.2.3 and §11.5.3, a date's negative offset, the
  `Goto errata` link text set inline) are in `doc/errata-read.md`'s last section.
- **The finding that changed the tree was in the gate**: `conformance::quote::occurs_in`'s space-free
  attempt kept hyphens, so a quotation corrected to the PDF's `cross-reference` failed and the
  conversion's `crossreference` passed. The attempt now takes out a hyphen between two letters once
  the spaces are gone, and keeps one beside a digit. The first gate run caught the order: with the
  hyphens judged before the spaces, `doc/md/`'s `block- progression` failed a blockquote in
  `pdf-model`'s `structure/tables.rs`; a test holds each case. The ledger's nine spans that quoted a lost compound are
  corrected, each checked against the extraction (one, under 7.5.1's row, is Annex C's sentence and
  was confirmed there by `quorra-retrieve section`).
- **Owed, listed by site in `doc/errata-read.md`**: 28 doc comments in eight crates quoting the
  conversion's spelling of a compound, each a one-word edit, left for a round whose gates cover
  `pdf-syntax`, `pdf-model` and the rest; two in `pdf-signature` owed a reading (`contenthints`,
  undecided). `48` is rewritten as what is: step 4 closed, step 5 and the 28 edits left.
- The branch is not at `main`: it is stacked on `round-3129`, which has not landed, and the
  orchestrator rebases it then. No teaching stage rests on the files changed.

**Gates.** `final.sh` on the final source (not at `main`; the stack under it has not landed), over `conformance`,
`pdf-retrieve` and `spec-errata`, the changed crates and every reverse dependency: fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 100 (622 of 623; the one failure is `records`, which waited on this paragraph; audit-diff expected 0),
rustdoc 0, conformance 0 without `records`, fuzz 0. The two stamps are equal. The first run, before the fix above,
had conformance 100 on that blockquote. Then `records` alone, on this paragraph: exit 0.

# 9286 — The disagreement sweep, and the hyphen the quotation gate required lost

Session 3136. Status: **accepted, built** (`tools/pdf-retrieve/examples/disagreement_sweep.rs`;
`conformance::quote::occurs_in`'s second attempt; nine spans of `doc/conformance/ledger.toml`).
`doc/todo/48`'s step 4. Context: ADRs 0252, 0253, 0257, 0309, 0375, 0426.

## The question

`doc/todo/48` recorded four ways the conversion `doc/md/` loses ISO 32000-2 — the errata
annotations, a truncated table row, shifted columns, and the hyphen of a word broken across a line —
each found by reading one passage, and asked for the sweep that looks for all of them at once: this
tree's own extraction of the PDF compared with `doc/md/`, every span where they differ reported under
its shape.

## Decision

- **The sweep is an example of `pdf-retrieve`**, beside `substitution_cost.rs`, for the same reason:
  `conformance` may not depend on anything this project generates (ADR 0252), so the comparison is a
  measurement and not a gate. Every page is read once, artifacts dropped; both texts are cut at the
  numbered headings the conversion and §12.3.3's outline share, the heading looked for in the
  extraction only from the page the outline gives it; each pair of pieces is compared word by word
  (Myers' shortest edit script, quotation marks and ligatures folded and nothing else), and every
  run of edits is given one shape. A difference in spacing alone is counted and is not a
  disagreement (ADR 0253). Its standard output is clauses, shapes and counts; `--spans <file>` writes
  both sides' words to a file that, like `doc/md/`, stays out of the repository (ADR 0187).
- **A hyphen at a line break is judged by the rest of the extraction, not by either program.** Where
  the extraction ends a line on a hyphen and the conversion joins the word, the hyphen is a
  compound's if the extraction writes the word hyphenated inside a line elsewhere and never joined,
  a typesetter's break if the opposite, and undecided otherwise. The text alone cannot do better: a
  hyphen at the end of a line is the one place the glyphs do not say which it is.
- **The quotation gate's second attempt takes out every hyphen that stands between two letters.**
  `occurs_in` already retried with the spaces removed, because the conversion splits words. It did
  not forgive the conversion's other loss, so a blockquote corrected to the PDF's
  `cross-reference` failed and the conversion's `crossreference` passed: the gate required the loss.
  The spaces go first, because the conversion also writes a compound as `block- progression`, and
  the hyphen is judged by the letters it joins once they have gone (the gate's first run found that
  case in `pdf-model`'s `structure/tables.rs`). A hyphen beside a digit is kept, because there it is
  a minus sign and changes a value; a test holds each case.
- **The ledger's nine spans quoting a lost compound are corrected** to the PDF's spelling, each
  checked against the extraction. The 28 doc comments that quote one in `crates/` are **owed**, not
  corrected here: they lie in `pdf-syntax`, `pdf-model`, `pdf-colour`, `pdf-font`, `pdf-render`,
  `pdf-archive-convert`, `render-cpu` and `test-scenes`, whose gates are most of the workspace's, and
  the change that lets them be corrected is this one. `doc/errata-read.md`'s section on the sweep
  lists every site.
- **A finding in `doc/md/` is a finding, not an edit of `doc/md/`**, as in 3a and 3b.

## Consequences

- The three witnesses `48` recorded are re-found without being looked for: Table 29's `/OpenAction`
  row as a truncated row under §7.7.2, Table 179's reordering under §12.5.6.7, and
  `Courier-BoldOblique` under §9.6.2.2 (undecided by the rule above; Issue #384 decides it).
- The gate is looser by the difference between a hyphenated and a joined word, in the space-free
  attempt only, which the first attempt still precedes; with the spaces gone that includes a
  subtraction between two letters, `a - b` against `ab`, which no blockquote is known to hinge on.
- The sweep measures disagreement, not error: a span is a question for the PDF, and its shape says
  what kind. Annex headings are not cut (the conversion sets `## Annex A` after its subclauses), and
  the clause 3 terms cut nothing, because the outline does not number them; both join the piece
  before them, and the run says how many.

# 9342 — Which text the quotation gate reads, measured, and the PDF first

Session 3143. Status: **proposed** — the choice is the owner's, `doc/questions/Q2643`; until it is
answered the gate checks blockquotes against `doc/md/` alone, as ADR 0252 says, and nothing that
changes a verdict is built. What is built is the measurement:
`tools/pdf-retrieve/examples/substitution_cost.rs`. `doc/todo/48`'s step 5. Context: ADRs 0187,
0252, 0253, 0257, 9286; `doc/todo/63`.

## The question

`tools/conformance`'s `every_quotation_is_the_standards_own_words` holds every rustdoc blockquote
against `doc/md/`, a conversion of ISO 32000-2 this project did not make. `doc/todo/48` has found
that conversion lossy in five ways — the errata it presents as current text, a truncated row, shifted
columns, the hyphen of a compound broken across a line, and minus signs (ADR 9286). The gate could
read this project's own extraction of `doc/ISO_32000-2_sponsored_EC3.pdf` instead, or both. ADR 0257
priced that once, with a comparison the gate no longer uses; the price is re-taken here.

## The measurement

The example now asks the gate's question exactly: the gate's population (a blockquote attributed to
another document is skipped, an equation under a clause whose formulas `doc/md/` dropped is
exempt), the gate's comparison (`quote::occurs_in` over `quote::normalise`d text — the earlier run
passed the extraction un-normalised, which is why it reported 211), and every heading or outline
item carrying the number, as `ClauseIndex::holds_quotation` takes any. Its standard output is the
figures; `--residue <file>` writes where each miss parts from the extraction, outside the tree.

| on this tree | `doc/md/` | the PDF through `pdf-retrieve` |
|---|---|---|
| 763 distinct clauses cited | 0 missing (1034 headings, about 30 ms) | 3 not outline items (946 numbered), and all 3 — clause 3's terms 3.2, 3.15, 3.23 — printed as a line of their own in clause 3's pages |
| 2 517 blockquotes the gate checks | 2 517 | 2 439 as the page reads; **2 486 with §14.8.2.2's artifacts dropped** |
| 13 equations `doc/md/` cannot check | exempt | **13 found** |
| found in one only | 31 (artifacts dropped) | 0 |
| reading all 1023 pages | — | about 8 s at `--profile gates`, about 19 s at `dev` (the profile `cargo test -p conformance` runs), per mode |

The 47 the artifacts account for are sentences a running head or folio interrupts at a page break.
The 31 that only `doc/md/` holds, sorted by the first fold that lets the gate's comparison find them
in the extraction (the example's `Markup`):

- **23 list markers.** The doc comment writes a Markdown list's `- `, where the PDF sets a `•` or sets
  nothing before a lettered item such as `a)`.
- **3 entities.** `doc/md/` writes `&lt;` and `&gt;`, and the quotations copied them.
- **2 table cells.** A `|` between two cells of a `doc/md/` table.
- **3 that no fold explains**, and two of them are the finding. §7.4.5's run-length rule and
  §12.3.5.2's EXAMPLE 2 each print a minus sign `doc/md/` loses — `257 - length`, and a date's
  `-07'00` offset — and the quotations in `pdf-syntax`'s `filter.rs` and `pdf-model`'s
  `collection.rs` carry the loss. **They are misquotations of the standard, and the gate as it
  stands cannot accept their correction**, because the corrected text is not in `doc/md/`: ADR
  9286's hyphen, one character over. `collection.rs`'s test document copies the same date, so its
  fixture is a §7.9.4 date with no sign before the offset. The third is §8.3.2.3's `1⁄72`, set
  with U+2044 FRACTION SLASH, which `doc/md/` and the comment both write `/`.

## What each choice would change in the gate's output

1. **`doc/md/` alone** (today). Nothing fails. The two misquotations stay, and so does every future
   quotation `doc/md/` corrupts, because the gate rejects the standard's own spelling of them; the 13
   equations stay unverifiable. No new dependency, no extraction time.
2. **The PDF alone.** 31 failures today — 28 mechanical (the list-marker, entity and cell forms
   rewritten, or the doc comment's list marker treated as the markup it is), one typographic fold
   (U+2044 beside the dashes `normalise` already folds), two corrections. The 13 equations become
   checked and `dropped_a_formula`'s exemption has no work left. Clause 3's terms need the
   line-of-its-own rule beside the outline. `conformance` gains a dependency on `pdf-model`, the
   crate whose extraction it would then trust, and about 19 s of dev-profile reading per run unless
   the extraction is cached in the target directory against the PDF's digest.
3. **The PDF first, `doc/md/` second** (recommended). A quotation passes if the extraction holds
   it; failing that, if `doc/md/` does, and then it is counted as held by the conversion alone,
   under a ceiling that starts at the measured 31 and may only fall. Nothing fails today. The two
   misquotations can be corrected and will pass; the 13 equations are checked; the output gains
   two lines, the conversion-only count with its sites and the sites only the extraction holds. The same dependency and time as option 2.
4. **Both, required together.** Rejected: no string holds in both where `doc/md/` lost a character
   the PDF prints, so the two misquotations could be neither kept nor corrected.

## Decision proposed

**Option 3.** Principle 5 makes the standard the only source of truth, and the PDF is the standard;
`doc/md/` is evidence about it, and the measurement shows the gate's dependence on that evidence
enforcing its defects on this tree twice now. ADR 0252's hazard — a defect in our extractor becoming
a defect in the standard — is real and is met three ways rather than by keeping the PDF out: the
extractor stays answerable to `pdftotext` in `pdf-model`'s `tests/text_extraction.rs`, a quotation
our extraction mangled still passes on `doc/md/` and is *counted* rather than silently accepted or
failed, and an extractor defect can make the gate accept a misquotation only by inventing the
misquoted words, which no extraction defect seen so far does (they lose characters, they do not
compose sentences). One weakening is the substrate's own and is written down: the extraction is bounded
by a section's pages rather than its lines, so a quotation of a neighbour on a shared page would pass
under the wrong number. The measurement finds no quotation the extraction holds and `doc/md/` does
not, so none passes on that bound alone today; the extraction-only sites the gate would print are where one would show. The ceiling makes option 3 converge on option 2 one reading at a time instead of
in one round. This reverses ADR 0252's one-way dependency, which is why it is asked, not taken.

## Consequences

- Until Q2643 is answered: the gate, its dependencies and its verdicts are unchanged; the two
  misquotations are recorded in `doc/todo/48` and left, because correcting them fails today's gate.
- If option 3 is answered: `conformance` reads the extraction (artifacts dropped, every outline
  item with the number, the section's pages), checks it first, keeps `doc/md/` as the second
  substrate under the ceiling, corrects the two quotations and the date fixture, and folds U+2044.
  The other `doc/md/` consumers — table captions, the ledger's notes, the Markdown documents'
  quotations — are not in this measurement and keep `doc/md/` until each is measured the same way.
- The example's earlier figures (ADR 0257's 29 readings) were taken with an un-normalised
  extraction and a comparison that has since changed; this ADR's table supersedes them, and the
  command reprints it.

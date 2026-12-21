# Q2643 — Does the quotation gate read the PDF first, with `doc/md/` second?

Source: round 3143; ADR 9342 (proposed); `doc/todo/48`'s step 5; ADRs 0252, 0257, 9286.
Status: **open** — answered when `A2643-does-the-quotation-gate-read-the-pdf-first.md` exists beside this file.

## What the round found

`tools/pdf-retrieve/examples/substitution_cost.rs` asks `tools/conformance`'s blockquote question of
both texts of ISO 32000-2, in the gate's own population and with the gate's own comparison. Of the 2 517
blockquotes the gate checks, this project's extraction of the PDF (running heads and folios dropped)
holds 2 486 and `doc/md/` holds all 2 517; the extraction also holds the 13 equations `doc/md/` cannot
check. Of the 31 only `doc/md/` holds, 28 are the conversion's markup copied into a quotation (23 list
markers, 3 `&lt;`-style entities, 2 table cells), one is a fraction slash, and **two are misquotations of
the standard**: `pdf-syntax`'s §7.4.5 and `pdf-model`'s §12.3.5.2 quotations lack a minus sign the PDF
prints and `doc/md/` lost. Today's gate cannot accept their correction, because the corrected words are
not in `doc/md/` — the same pathology ADR 9286 found for hyphens. Every clause the tree cites is in the
PDF's outline or, for clause 3's three terms, printed as a line of its own.

## What the tree does meanwhile

Nothing changes: the gate reads `doc/md/` alone, `conformance` depends on no extraction (ADR 0252), and
the two misquotations stay, listed in `doc/todo/48`.

## The ask

Which text does `every_quotation_is_the_standards_own_words` check a blockquote against?

1. **The PDF first, `doc/md/` second** (recommended). Passes if the extraction holds it, else if
   `doc/md/` does, counted under a ceiling of 31 that may only fall. Nothing fails on the day; the two
   misquotations become correctable; the 13 equations become checked. Cost: `conformance` depends on
   `pdf-model`'s extraction, reversing ADR 0252's one-way rule, and reads 1023 pages per run (about
   19 s in the dev profile, less if cached against the PDF's digest); a quotation of a neighbouring
   clause on a shared page could pass under the wrong number, printed if it ever does.
2. **The PDF alone.** The end state of 1, in one round: 31 failures to clear first (28 mechanical, a
   fold for U+2044, two corrections). Same dependency and time.
3. **`doc/md/` alone**, as now. No cost; the conversion's losses keep binding the tree's quotations.

Both is not offered as "required in both": no text satisfies both where `doc/md/` lost a character.
The other consumers of `doc/md/` (table captions, ledger notes, the Markdown documents) are outside this
question and keep it until each is measured.

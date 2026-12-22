# 9806 — The quotation gate reads the standard's PDF first

Status: accepted. Session 3232. Builds ADR 9342's option 3, the owner's `doc/questions/A2643`. Amends
ADR 0252. Code: `every_quotation_is_the_standards_own_words` in `tools/conformance/tests/conformance.rs`,
`tools/conformance/test-support/standard_pdf.rs`, `quote::normalise`.

## Decision

1. **A blockquote is looked for in the PDF, then in `doc/md/`.** The PDF's text is this project's own
   extraction, §14.8.2.2's artifacts dropped, over the pages the outline gives the clause; every outline
   item with the number is asked. What neither holds fails.
2. **What only `doc/md/` holds is counted, under a ceiling that may only fall.** ADR 9342 measured 31. This
   round leaves 28: U+2044 FRACTION SLASH is folded to `/`, and the two misquotations are corrected, so
   the constant is 28. The gate prints each site.
3. **What only the PDF holds is printed**, because a section is bounded by pages it shares with its
   neighbours, and a quotation under the wrong clause's number would show there.
4. **An equation is a quotation like any other.** The exemption for an equation under a clause whose
   formulas `doc/md/` lost is gone from the gate: the 13 it covered are all found in the PDF.
5. **The dependency is a test's.** `pdf-model` and `pdf-syntax` are dev-dependencies of `conformance`; its
   library and programs still depend on `thiserror` alone, so the ledger's tools run without them. Building
   any one conformance test now builds `pdf-model` first, which is the cost of that.

## The two corrections

§7.4.5 copies a byte "257 - length" times (`pdf-syntax`'s `filter.rs`), and §12.3.5.2's EXAMPLE 2 dates its
message with a `-07'00` offset (`pdf-model`'s `collection.rs`, in the comment and in the fixture copied from
it). Both had lost the minus sign `doc/md/` lost. The code was right in both places.

## Cost, and why nothing is cached

The 1023 pages are read by as many threads as the machine gives: 2.9 and 5.1 s in two runs of the `dev`
profile beside other lanes' builds, where ADR 9342 priced one thread at about 19 s. The whole test took 5.8
and 10.6 s, against 3.8 s for the gate that read `doc/md/` alone. A cache keyed on
the PDF's digest was the fallback if this were not small. It would also have had to be keyed on the extraction's
own code, or a change that broke the extraction would be judged by the text read before it.

## What keeps it honest

ADR 9342 has the argument: the extractor answers to `pdftotext` in `pdf-model`'s `tests/text_extraction.rs`, a
quotation it mangles is counted rather than failed, and it loses characters, it does not compose
sentences. `teaching`, `portable_quotes`, the ledger's notes and the Markdown documents still ask `doc/md/`
alone (`doc/todo/48`, step 5).

# 10950 — Two documents are compared where they are read

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** A command asks for the older and the newer file, pages, and words only or everything. After a wait a new document opens: a first
page with counts, then the pages side by side with coloured marks, Next and Previous, and a filter for formatting [A-compare, F-manual p. 101,
X-compare]. It goes wrong when old and new are the wrong way round, when a page was put in and every page after it differs, and on scans. There is
nothing to undo. SumatraPDF writes no report: two panes scroll together and a key goes to the next change [S-compare].

**In special tools.** ABBYY remembers pairs, warns while it works and saves the list of differences [Z-abbyycmp]. DiffPDF asks one thing, words or
appearance [Z-diffpdf]. diff-pdf answers a script with its exit status [Z-diff-pdf].

**In ours.** Nothing for a person. The parts exist: a page's text with the place of each word (`crates/viewer-core/src/select.rs`), and a comparison
of two rasters for our tests (`crates/raster-compare/src/lib.rs:127`).

## Decision

We should have it, and the best way is SumatraPDF's with a list added.

1. **View > Compare with…** takes the open document as the older one and asks for the newer; a button swaps them. With two tabs open the other tab is
   offered first.
2. Two panes, pages matched by their text before anything is marked, so a page put in is one change and not a hundred.
3. A **Changes** tab in the panel: one line for each, with the page, what it was and what it is. A click goes there; keys go to the next and the
   previous. Pages appear in the list as they are compared, so the first change is there before the last page is read.
4. Words first; **Show also what looks different** adds the drawing's differences.
5. A page without text says so in the list, and offers recognition (ADR 10952) rather than reporting no change.
6. **Save the list** as text or a table. No report document is composed.

Better than Acrobat's because the two files stay the files: one can select, search and zoom in them.

**By system.** None beyond each window's own split view (ADR 10981).

**Beneath the window.** No clause; a reading of two documents. A new module over page text in `viewer-core`, matching pages by text and words by a
difference of sequences, under a budget of time and memory, each document in its own confined worker so neither can reach the other.

**Scope.** None of `CLAUDE.md` needs to change: no mark is written.

**Size.** Four to six rounds after the split view: matching, the list, the windows, appearance.

**Left to the owner.** Whether comments and field values count as changes. Proposed: named in the list, off by default as in the products.

**In charge.** This ADR for comparing any two documents; ADR 10906 is its use for a signed version. *What looks different* is one comparison of
pictures, built once with ADR 11054 or 11103, whichever comes first, and used by all three.

## Not chosen

- A result written as a new PDF: a composed page is on the far side of the authoring line, and the reader loses the files they compared.
- A comparison by an assistant that describes the change in sentences: what is said cannot be checked against the place.
- A PDF against a Word file, as Power PDF and Draftable do [T-home, Z-draftable]: we would need a reader for Word files. Printing the Word file to PDF
  first does it.

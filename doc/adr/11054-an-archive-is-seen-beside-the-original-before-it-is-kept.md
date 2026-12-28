# 11054 — An archive is seen beside the original before it is kept

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3462.
Clauses: ISO 19005-2 section 6.2. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** Acrobat shows its report in a tree with a way to the place, and can write it as a document with the places on layers; the fixed file is
the one open [a-report]. Sejda, PDFsam and Stirling show nothing before saving; Stirling keeps versions one can go back to [st-editor]. No product read
draws both files and shows where they differ.

**How it goes wrong.** A replaced font is a line in a report. That the last word of a table now runs out of its cell is found years later.

**Ours.** The converter names each loss with its page. The core draws both files. Nothing puts them side by side.

## Decision

1. In step 3 of ADR 11053, a click on a loss opens the page as it is and as it will be, **one over the other**, with a key held (or a slider) to go from
   one to the other. The eye finds a change by its flicker better than by two pictures apart.
2. **The pages where any point differs are listed**, by drawing each once at the screen's resolution, both ways, in the worker, after the dialogue is
   there: *4 of 72 pages look different*. The list fills while one reads; *Save* does not wait for it.
3. A difference the converter did not announce is marked as such. That is a defect of ours, and the person sees it first.
4. **Command line**: `archive … --show-changes` prints the pages that differ and by how much, and the exit status stays what it is.
5. The same view serves every task that may change what is seen: smaller (11056), redaction (10954).

**Systems.** None.

**Beneath.** Two documents open in one worker and the processor's drawing of each (`render-cpu`), compared point by point. Comparing two documents for
their *content* is ADR 10950.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 2 rounds.

**Left to the owner.** The word of 2026-12-23 put a *comparison run* outside the converter. This is a look before saving, in the window, and writes
nothing; proposed as allowed. If not, points 2 to 4 go and point 1 stays.

**In charge.** This ADR for the look before saving. The comparison of pictures beneath it is built once, here or with ADR 10905, whichever comes
first, and used by both.

## Not chosen

- *A measure of likeness in per cent*: it says nothing about the one line that is wrong.
- *Two pictures side by side*: half the size, and the eye has to do the comparing.

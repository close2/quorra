# 11061 — Several pages go on one sheet when printing, and into a file only by the owner's word

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Clauses: ISO 32000-2 §8.10, §12.2, Table 147. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** pdfcpu: n-up, booklet, poster and cut, each into a new file [pdfcpu]. cpdf the same [cpdf], mutool a poster [mutool], SumatraPDF n-up and booklet
by command, with blank pages added to a multiple of four, and a poster by a script [su-cli] [su-poster]. CUPS puts several pages on a sheet while printing
[cups-opt]. In print dialogues it is a choice beside the preview.

**How it goes wrong.** A booklet comes out with every second side upside down, because the sheet was turned over the wrong edge; SumatraPDF's page has to say
which edge. MuPDF's poster with an overlap makes tiles of different sizes, says the same page.

**Better in a specialised tool.** pdfcpu, for the choice of sheets and guides for folding.

**Ours.** 1, 2 or 4 pages on a sheet when printing (`crates/print-windows/src/bin/quorra-print/options.rs:15`, and in the windows). No booklet, no poster,
nothing into a file.

## Decision

1. **When printing**, in every window and by command: 1, 2, 4, 6, 9 or 16 on a sheet; **booklet**; **poster** over *n* sheets with an overlap and marks for
   cutting. Paper is where these are wanted.
2. **The preview is the sheet**: front and back of a booklet's first sheet, and a small folded picture. Choosing *booklet* sets both sides and the
   short edge by itself, and says so. Where a printer cannot do both sides, it prints the fronts, waits, and shows how to put the stack back.
3. **Command line**: `quorra-print --n-up 6 --booklet[=right] --poster 2x2 --overlap 10mm`.
4. **Into a file**: *Print > Save the sheets as a document*, and `pages --n-up 4`, only if the owner says so (Scope). It would place each page as a form
   (§8.10) and keep its text and lines; links would be placed along, fields become marks, both said.

**Systems.** CUPS and Windows' own dialogue have an n-up too; ours is used and theirs left at one, or a page is made small twice.

**Beneath.** `crates/print-job` places pages already. A booklet is an order and a turn.

**Scope.** Points 1 to 3: none. Point 4: `CLAUDE.md` says *no layout engine* and names *splitting, merging, reordering, rotating, extracting and optimising*
as assembling. A sheet of whole pages holds no mark a producer did not make, except cutting marks. The list would gain *several pages on one sheet*.

**Size.** 3 rounds for 1 to 3; 2 for 4.

**Left to the owner.** Point 4.

## Not chosen

- *Taking point 4 as decided by the amendment on pages composed of the document's own content*: that one is about an archive that would lose content otherwise.

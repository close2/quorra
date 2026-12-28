# 11067 — The silent printer can be asked what there is, and prints as a dialogue does

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3462.
Clauses: ISO 32000-2 §12.2, Table 147. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** SumatraPDF is what people use for this: `-print-to`, and settings in one word list, ranges also backwards, odd and even, turned, mono or
colour, a tray by its name or by the page's size, a size typed in millimetres; the document's own wishes are kept unless one says otherwise; `-list-printers`
prints the exact names of papers and trays; each kind of failure has its number [sumatra-pr] [sumatra-cmd]. PDFtoPrinter does folders and lists, and prints
nothing without a word where the printer's name is wrong [pdftoprinter]. Acrobat's `/t`: users report that it ignores the printer named and that the reader
stays open [ac-prn] [ac-cmd].

**How it goes wrong.** A name of a tray is not the one the driver has. The job was handed over and died in the queue; SumatraPDF says it cannot know.

**Better in a specialised tool.** SumatraPDF for choice, ours for certainty.

**Ours.** What SumatraPDF lacks: following the job until it is printed (`--wait`), a status for losses and a package without printing (`--dry-run`), a
locked worker (`crates/print-windows/src/bin/quorra-print/options.rs:15`). Missing: the list of printers, odd and even, backwards, mono, turning, a typed
size. The windows' printing knows odd, even, backwards and the document's wishes already (`crates/viewer-host/src/printing.rs:323`, `:450`, `:510`).

## Decision

1. **`--list`** names the printers, the one used by default marked; `--list --printer X` its papers, trays, both sides, colour, dots per inch, each with the
   word this program takes for it; as JSON too. A wrong name is answered with the names there are.
2. **`--only odd|even`, `--reverse`, `--colour mono|colour`, `--turn 90`, `--paper 76x130mm`, `--tray page-size`**, booklet and poster by ADR 11061.
3. **The document's own wishes** (Table 147: copies, both sides, scaling, range, tray) are taken where the command names nothing, and said in the report;
   `--ignore-document` leaves them out. A document that wishes for 500 copies is held to one unless the command agrees.
4. **Window**: the same words stand in the print dialogue, and *Keep these settings…* there makes a named set (*Labels*, *Draft on both sides*), which
   `--set Labels` takes.
5. The arrangement of sheets comes from the code the windows use, so that both print alike.

**Systems.** Windows today; Linux and macOS by ADR 11069.

**Beneath.** `crates/print-windows`, `crates/print-job`; the arrangement moves out of `viewer-host` to where both can reach it.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 2 rounds.

**Left to the owner.** Nothing.

## Not chosen

- *All settings in one word list*, as SumatraPDF has: ours are options like any other, completed and checked one by one.
- *SumatraPDF's own option names as a second set*: tempting for those who change over; a page with both columns serves them.

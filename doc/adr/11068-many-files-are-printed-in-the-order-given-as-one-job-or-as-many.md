# 11068 — Many files are printed in the order given, as one job or as many

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** PDFtoPrinter: wildcards, folders with what is below them, a table of files with printer and copies each, and a rehearsal that prints
nothing [pdftoprinter]. SumatraPDF prints all files named [sumatra-cmd]. CUPS holds jobs until a time and puts sheets between them [cups-opt].

**How it goes wrong.** Forty files come out mixed with a colleague's. One of them fails, and one finds out by counting.

**Better in a specialised tool.** PDFtoPrinter's table and rehearsal.

**Ours.** Several files in one run, a job each, the worst status at the end (`crates/print-windows/src/job/mod.rs:58`).

## Decision

1. **Command line**: folders and patterns are taken, in the order of names as a person counts (*2* before *10*); `--from list.csv` with columns by our options'
   names; `--rehearse` prints the list of files, sheets and trays and nothing on paper.
2. **`--as-one`** makes one job of all, so that nothing comes between; each file begins on a new sheet, also on both sides.
3. **All are opened first**; if one cannot be, nothing is printed unless `--go-on` says so. That is the opposite of ADR 11051, on purpose: paper is not
   taken back.
4. **Window**: *File > Print several…*, a list where files are dropped and moved, with sheets for each and in all, and *as one job*. Marking files in the file
   manager and choosing *Print with Quorra* opens it (ADR 11073).
5. The report has a line for each file, with its place in the queue.

**Systems.** By ADR 11069 for Linux and macOS.

**Beneath.** `crates/print-windows`: the package takes more than one document's pages in a row.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 2 rounds.

**Left to the owner.** Nothing.

## Not chosen

- *Sheets between the files*: a page we would compose. The new sheet for each file is enough.
- *Printing at a later time*: the system's timer.

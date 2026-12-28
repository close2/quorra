# 11069 — Linux and macOS print without a window too

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3462.
Clauses: ISO 32000-2 §12.2, §12.5.3. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** `lp` and `lpr` take a PDF, with pages, both sides, several on a sheet, trays, and named sets of settings kept for a printer
[cups-lp] [cups-opt]. SumatraPDF, new on these systems, makes a file ready to print there and prints directly on Windows only [su-cli].

**How it goes wrong.** What comes out is drawn by whatever program the print system calls for PDF, not by the one that showed the document. So a page may
look right in the window and wrong on paper, and nobody says so.

**Better in a specialised tool.** `lp`, for being there.

**Ours.** The windows print there, through their toolkit. No program does without one; `quorra-print` is built for Windows only
(`.github/workflows/ci.yml:1464`). `doc/questions/A1762` item 3 says: *No CUPS work now; revisit after Phase 1.* That phase is behind us.

## Decision

1. **`quorra print` with the options of ADR 11067** on both systems, sending to a queue what **our** drawing made.
2. **What is sent**: a PDF of our making where the queue takes one, else the page as a picture at the printer's resolution, in the form that all printers
   without a driver of their own take. Which of them is a study's to say, as RFC 0017 was for Windows; the losses are named as there.
3. **`--wait`** and the statuses are the same as on Windows.
4. `--list` asks the print system. No driver, no settings of ours on the machine.
5. **Window**: nothing new; the same words in the same dialogue.

**Systems.** This is the difference. Paper in Letter or A4 comes from the queue.

**Beneath.** `crates/print-job` has the sheets; new is a crate that speaks to the print system over its own local address, in plain Rust, from the unconfined
host. The document stays in the worker.

**Scope.** None of `CLAUDE.md` needs to change. A document can still name no printer.

**Size.** 1 round of study, 3 of building.

**Left to the owner.** **Whether now**, since item 3 of his answer said later. Proposed: after the page work in the windows.

## Not chosen

- *Handing the file to `lp`*: a line of shell does that, and it is another program's drawing.
- *Linking the print system's C library*: its protocol is open and small, and principle 3 wants a C part justified.

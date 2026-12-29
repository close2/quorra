# 11065 — A file that had to be mended is said to be, and can be mended for good

Status: accepted (`doc/questions/A2948`). Points 1, 2, 3 and 5 are built (ADR 11220); the window is not. Sessions 3462, 3469, 3483.
Clauses: ISO 32000-2 §7.5.4, §7.5.5, Annex C.4. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** SumatraPDF has *Repair* and says how to look whether it worked, and that lost pages come out empty [su-repair]. qpdf mends while reading, warns,
and ends with 3; `--check` looks without writing [qpdf-cli]. Sejda has it as a tool [sejda-desktop].

**How it goes wrong, run here** with the first 60 kB of a file: qpdf warned five times and ended with 3; mutool warned and ended with 0; pdfcpu and
cpdf gave up; Ghostscript ended with 0.

**Ours was the worst kind of right**: the file was mended, split into three good-looking pages, and **not a word was said, status 0**, though a font on page 1
had lost its end. `pages` and `merge` were as silent; `render` and `optimize` did say something, with 3. The reader keeps a list of every mending (`pdf_syntax::Document::repairs`), and no verb
asked for it. One status, 2, stood for no such file, no PDF, and a password.

## Decision

1. **Every verb reads that list** and warns: *the file's table of contents was missing and was rebuilt; the file seems cut short after 60 kB; 1 font is
   incomplete (page 1)*. Status 3. One line a kind of mending, naming the clause and the first objects. The list holds what the run
   read, so a verb that reads one page speaks for that page; the walk that counts incomplete fonts, pictures and pages runs only where the
   table of contents had to be rebuilt, since it reads every object. `attachments` and the archive conversion say the same.
2. **Three more statuses**: 7 *there is no such file or it cannot be read*, 8 *a password is needed*; and a third, 9 *the file is not what it claims to be*, which only a check gives (ADR 11055). 2 stays *the file defeated us*. The table is one for
   all our programs but `quorra-print`, which has its own and keeps it. `quorra-draw` had its own too and now ends by this one: 1 for a wrong
   call, 4 for a page it declines, 6 where the machine has no device. The table is RFC 0002 section 4.4's.
3. **A verb**: `repair in.pdf -o out.pdf`: everything that can be reached, written anew, then opened again and compared. The report lists what was mended,
   what was lost, and pages that are empty or incomplete. `--check` stops before writing.
4. **Window**: a mended file shows one line: *This file is damaged. 11 of 12 pages are complete. What is missing · Save a mended copy*. Pages with a
   loss have a mark in the Pages panel.
5. A file whose page tree itself had to be guessed is written by `repair` and still refused by the others, as the refusal they have explains.

**Systems.** None.

**Beneath.** `pdf_syntax::Document::repairs`, `crates/pdf-transform`. Annex C.4 advises the rebuilding; what goes beyond it is ours, and named so.

**Scope.** The mended copy holds what the producer wrote as far as it was there. Nothing is made up.

**Size.** 1 round for points 1 and 2, 2 for the verb, 1 for the windows.

**Left to the owner.** Whether writing a guessed page tree is wanted under that name. Proposed: yes, since the person asked for a repair and is told. Accepted with the plan (`doc/questions/A2948`).

**In charge.** This ADR for damaged files, and for the one table of statuses. Unsaved work is ADR 10983.

## Not chosen

- *Mending without a word*, as readers do: on a screen it is kind, in a new file it is a loss nobody hears of.

# 11304 — A window speaks in the reader's words, and the terminal in the standard's

Status: accepted, 2026-12-29. Amends point 3 of ADR [10759](10759-what-the-program-has-to-say-stands-in-one-line-above-the-page.md) and points 3 and 10 of ADR
[11213](11213-one-line-above-the-page-its-kinds-and-the-list-that-keeps-them.md). Code: `crates/viewer-host/src/plain.rs`; the gate is `crates/viewer-host/tests/plain_words.rs`.

## The question

A window said *this link declines — GoToR: Table 203's /F names no file* and *the annotations are not drawn (§12.5.5)*. A person who never read ISO 32000-2 learns nothing from it, not even whether
something is wrong. The clause is worth much to whoever checks this program against the standard, and `CLAUDE.md` asks for it beside the code. One sentence served both. Where may a clause stand?

## Decision

1. **Where a clause may stand**: in a comment, in a record, on the terminal, in a trace, in the text of an error a library gives a program, and in a report a command writes.
2. **Where it may not**: in anything a window shows or has read aloud. The line above the page, *Notices*, panels, tips, menus, cards, questions, titles, the search for a command, and what a screen
   reader is given. The same holds for a table's number, a key of the format, and the number of an ADR or an RFC.
3. **One sentence, and its source in brackets of its own.** The sentence says in a reader's words what is the matter and, where there is something to do, what. After it come brackets that open with the
   source: *this link was not followed: it names no file (ISO 32000-2 Table 203's /F)*. The terminal prints the whole. A window shows `viewer_host::plain::plain` of it, which leaves the brackets
   out. So nothing is said twice in the code, and the two cannot drift apart.
4. **It is done where a window takes a sentence in**, not where one is made: in `say` of each window and of the C interface, in the line and *Notices*, in the question, the title and the tree for a screen
   reader. A sentence nobody thought of goes through it too.
5. **A sentence without plain words is never shown as it is.** A part that still names a clause, a table or a key is replaced by *there is a detail that only the exact words of the format describe*, and what
   stands before its colon is kept. That is a net and not a wording: the gate fails on every string of the windows' crates that would need it.
6. **What a file or a person wrote is not touched.** Words in quotation marks and in the isolates that hold a name (U+2068, U+2069) are left alone, and so is a name such as `Vertrag (§5).pdf`.
7. **What stands in a widget as it is** — menus, tips, levels, the cards for printing and passwords — passes through nothing, so it states no source at all.
8. **A trace is not in *Notices*.** `trace_line!` prints it on the terminal alone. ADR 11213 kept everything the program prints; a trace is for whoever measures the program and has only its own words.

## What holds it

Four tests in `plain_words.rs`. Every string in the source of the nine crates that make windows, its brackets left out, names no clause, table or key; a string no window shows is left out by the name of its file
or by a comment that begins `exact words:` and says where the words stand. The tables of menus and restrictions state no source at all. What is said of the documents the windows' tests open, of the
file, its first page and its signatures, has plain words. And the reader of strings is itself tested.

`pdf-model`, `pdf-signature` and the converter hand sentences of their own to a window, and the first of these tests does not read those crates. The sentences a person meets through them were rewritten:
what is not sent with a form and why, why a signature no longer holds, why a script was not run. Over the files of the pdf.js corpus not one sentence needed the net of point 5; a conversion's report still can.

## What it costs

*Notices* no longer has the clause. Whoever wants it starts the program from a terminal. A few sentences say less than they did, since *part of this page is not written as it should be* stands for any of a hundred
small departures; which of them it was changes nothing a reader could do.

## Not chosen

*A second string beside each sentence*: some six hundred pairs, and nothing would hold the two halves together. *A switch that shows the clauses in a window*: it is what the terminal is for, and one more thing to explain.
*A search and replace at the window alone, with the old sentences*: it takes a number out and leaves *names no*.

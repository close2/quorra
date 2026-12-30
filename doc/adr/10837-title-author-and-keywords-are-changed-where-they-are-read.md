# 10837 — Title, author and keywords are changed where they are read

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3459. Clauses: ISO 32000-2 §14.3.2, §14.3.3, §12.4.2. Built by ADR 11314.

## Context

**Elsewhere.** Document properties, a page with title, author, subject, keywords; behind a button all the metadata as a tree, to add from a file,
replace, delete, or save as a pattern [A-meta]. Nitro the same four with a button for more [N-meta]. PDF Arranger has it too [O-arranger].

**How it goes wrong.** The title in the window's bar is *Microsoft Word - Document1* and nobody knows where it comes from. A file can hold the title
twice, in the old place and the new, and a program changes one.

**Better in a specialised tool.** Photo and music programs: many files chosen, a field changed for all. For PDFs, a file manager's properties page.

**Ours.** The *Document* panel shows the facts (`crates/viewer-host/src/panel.rs:2162`). The four, and the packet beside them, are written in place,
in the language typed, for the file system faces (`crates/pdf-transform/src/update.rs:202`, `:214`; ADR 4603). No window offers it.

## Decision

1. **In the *About* panel, which *File > Details…* opens, the four are fields.** A click, one types, Enter. No dialogue, no *Edit* button; a pencil shows at a field under the
   pointer.
2. **Both places are written** by the code that is there, so they never disagree. Where they disagree in the file, the panel shows both and asks
   which.
3. ***Take the title from the page*** offers the first page's largest line where the title is empty or ends in `.doc` or the like.
4. The author's name of the *document* is not the person's name for notes; the panel says so by standing apart from it.
5. ***All that is known about this file*** opens the packet as a list of names and values, to read, to delete single ones, to save. **To send a file
   without them** is the clean copy's tick (10842).
6. An edit like any other: undone, and written by the next save.

**Systems.** The file faces give the same fields to the system's own file manager already.

**Beneath.** The plan's writer as an edit in the log. **Size:** 1 round.

**Scope.** No marks. "What a *user* does to a document already open" is about notes and fields; ask once with 10819 and 10827.

**Left to the owner.** That reading.

**In charge.** This ADR for the window; ADR 11062 for the command; ADR 10956 for taking out all that a file says of its maker.

## Not chosen

*Loading a pattern of metadata*: the batch tool.

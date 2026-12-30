# 11332 — The earlier states of a file are listed and opened to be read

Status: accepted, 2026-12-30. Builds ADR 10842 point 5 and ADR 11071 point 3. Clauses: ISO 32000-2 §7.5.5, §7.5.6, Annex F. Code: `pdf_syntax::Document::ends`, `viewer_core::Viewer::earlier_states`, `viewer_host::earlier_states`.

## Context

§7.5.6 has a save append, so a file up to an earlier end is that file as it was. The program could open the one a signature covers (ADR 3992) and no other.

## Decision

1. **A state is an end of the file**: a `startxref` that names a section of the file's own chain, with the end-of-file marker after it. Counting the sections instead would give a file laid out for the web (Annex F) two states, though it was written once and
   its first section is no file by itself.
2. **The list has the newest first**, each with its number, the day where the document says one in it, and what the save did in a few words: pages added, taken out or changed, notes, fields, a signature, the title or the author. A page counts as changed
   where what it shows did, and not because a note was put on it. What does not show is *Nothing that shows on a page.*
3. **The day is the document's word and not a proof.** It is given only where the state's own record of it differs from the one before or is the first; a save that wrote none has none, and no day is made up from the file.
4. **One opens in a tab of its own, to be read**, by the one way a signed state does, at the page and the place one was at (ADR 11339): nothing can be changed or saved in it, and its name says which state it is.
5. **A hundred states at most are read for the list**, the newest; how many more there are is said. Nothing is read of any of them until the list is asked for.
6. **A file with one state has the row dimmed**, with that as the reason. So has a window that has no such list: the confined ones, whose worker keeps no second document, and the one behind the C interface, which has no call for it yet.

## Not chosen

*Two states side by side, with what differs*: ADR 11070 is the comparison, and it can be given two of these. *Going back to one*: a copy of it is what a person wants then, and opened it can be printed and copied from. *A row for each signature as well*:
a signature's state is in the panel beside the signature.

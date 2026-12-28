# 10604 — A list of a document's parts ends with a sentence and not in silence

Status: accepted. Session 3412. Findings 3259-L03, 3187-S4, 3259-L01, 3223-T26. Clauses: ISO 32000-2 §7.9.6, §7.11.4.2, §12.3.5 (Table 155),
§12.5.6.14. Follows ADRs 4393, 9717.

## Context

A reader needs bounds on what it lists, because the file states how much there is. Three lists of embedded files, a collection's order
and the document's scripts stopped at theirs without a word. The names of related files had a bound on their number and none on their
bytes, though one string may be the name of every pair. A page's popup windows copy the text of the annotation they belong to, and any
number of them may belong to one.

Apart from that, a column of compressed sizes showed Table 155's figure, "the length of the embedded file stream, as identified by the
Length entry in the embedded file", and was sorted by the length of the data held, which differs in every encrypted file.

## Decision

1. Each of these readings records a cut where it stops (ADR 4393), and the window says each bound once per document (ADR 9717):
   `model/listed-files`, `model/document-scripts`, and the name tree's own.
2. The files panel ends with a row where the list is as long as the bound: "This list ends at 4096 embedded files. Any the document
   holds beyond them are not listed." It says "any" because a list exactly that long looks the same to the panel, and a person who
   looks for a file should know that its absence proves nothing.
3. The names of one specification's related files are bounded together, at 4096 × 256 bytes (`model/related-name-bytes`).
4. The words of one page's popup windows are bounded together, at 32 MiB (`model/window-words`). The window that crosses the bound
   keeps its words, so a single long text is never the one that goes. The windows after it stand without words.
   What a person or a script retyped a note to is counted in place of the file's text, and is what the window shows. The one window a note opens
   for itself shows it past the bound too.
5. The size column is sorted by the figure it shows.

## Not chosen

*One shared text for all windows of an annotation.* It would save the memory in this process, and every window would still be written out
in full over the confined wire and into the host's controls.

## Consequences

The panel's row does not tell of a name tree cut inside (its depth or its number of nodes); the window's report does. A row for it would
need an answer that says how a list ended, which every host's interface would carry.

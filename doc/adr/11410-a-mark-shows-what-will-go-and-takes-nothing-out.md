# 11410 — A mark shows what will go and takes nothing out

Status: accepted, 2026-12-30. Builds point 1 of ADR 10954. Clauses: ISO 32000-2 §12.5.6.23, §12.5.5, §12.5.3. Code: `crates/pdf-model/src/view/redaction.rs`, `crates/viewer-core/src/redaction.rs`,
`crates/viewer-host/src/annotating/blacking.rs`.

## Decision

1. ***Black Out…* takes the marked words, or becomes a marker where none are.** A drag over words marks them line by line; a drag beside words, or with Ctrl held, draws a frame round a place. Every window decides which
   of the two by the same rule: whether there is text under the press.
2. **By keyboard alone**: Enter puts a frame in the middle of what shows, the arrows move it, Shift with them sizes it, Enter marks and Escape gives up.
3. **A mark is an annotation in the log beside the document**, a step to undo like any other, with its sentence in *What I Changed*. The page keeps its content: the clause has two steps, and this is the first.
4. **A red frame with the text readable, and the colour that will stand there while the pointer or the keyboard is on it.** Both are in the mark's own appearance dictionary, normal and rollover (§12.5.5), so another
   program shows the same. A mark the file brought without them is drawn in the same way and is not written differently.
5. **The frame is the bounding box of each quadrilateral**, because that is the region the removal takes. A slanted line shows a frame as large as what will go.
6. **Three fills, black, white and grey, and never words** (`doc/scope-ratifications.md`).
7. **A mark prints** (`/F` 4). The standard says nothing about it. A page printed for somebody to agree to the marks has to show them, and a mark that vanishes in print would look like one that was carried out.

## What it costs

A letter's foot, a *p* or a comma, stands out under the frame of its line, because the quadrilateral over words begins at the line of writing, as a highlight's does. The removal takes whole letters, so nothing of it stays.

## Not chosen

- **Black at once.** It would look like a page with something taken out, and people have sent such files.
- **Other colours.** Three are enough to be seen, to be printed and to be quiet; a fourth is a question at every use.

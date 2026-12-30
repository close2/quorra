# 11350 — A name given in the box of a note is kept as the setting

Status: accepted, 2026-12-30. Joins [11356](11356-a-comment-s-state-is-said-in-a-reader-s-words.md) point 5 and [11346](11346-one-dialogue-holds-the-settings-and-one-the-levels-of-a-document.md).
Code: `viewer_host::noting::at_the_box`, `crates/viewer-ui/src/bin/quorra/noting.rs`.

## The question

The box of a note asks once for a name, where none is set. The settings have a row *Name on your comments*, and keep it. The two were built side by side: the box named the person for
this run, and the row went on saying *No name* over comments that bore one.

## Decision

1. **The name typed in the box is that row's**, and is kept as one typed there: every open window has it, and nobody is asked again at the next start.
2. An empty answer changes nothing that is kept. The box does not ask again in this run.
3. Where the organisation fixed the row, the name holds for this run and the window says why it was not kept.

`doc/questions/A1346` stands: no window fills a name in by itself. Here a person typed it, for their comments.

## Not chosen

*For this run only*: a person who answers comments every day would be asked every day. *A tick beside the line, to keep it or not*: a second question inside the first.

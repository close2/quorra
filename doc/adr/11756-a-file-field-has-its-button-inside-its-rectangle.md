# 11756 — A file field has its button inside its rectangle

Status: accepted. Clauses: ISO 32000-2 §12.7.5.3 (Table 231, FileSelect).

## Context

Of a field with *FileSelect*, Table 231 says that "the text entered in the field represents the pathname of a file whose contents shall be submitted as
the value of the field". The GTK and Qt windows put a button beside the box. The Windows window had a box only, so a person had to type the path.

## Decision

- The button stands **inside the field's `/Rect`**, at its end, and takes at most half of it. Beside the rectangle it would cover what the producer put
  there.
- It opens Windows' own file dialogue, for a file of any kind. What a file field sends is the recipient's to judge.
- **A file chosen is a field filled**: the value is set and committed at once, as a line typed and left is. Choosing nothing changes nothing.
- The box and the button are one thing for the keyboard: Tab goes from one to the other, and neither going to the button nor coming back commits the
  line half typed.
- Another document brought in front while the dialogue stands gets nothing. The answer belonged to the field it was asked for.

## Consequences

The path is a value in the document like any other, and what is sent is read as the form is submitted (§12.7.6.2), under the levels that stand there.

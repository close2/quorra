# 9754 — A page's picture lies under the controls of its form

Session 3224. Status: **accepted**. Found by walking the GTK window under Xvfb. Extends ADRs 0244 and 0630.
Clauses: ISO 32000-2 §12.7.4.1, §12.7.5. Code: `refresh`'s placement of the pictures in
`crates/viewer-gtk/src/host/react.rs`.

## Context

The GTK window keeps the page's pictures and the controls over it in one `GtkFixed`, which draws a later child over an
earlier one and gives it the press. The controls are placed as the document opens, and the first picture was added with
the first frame, so it lay over them. A form's fields showed as an empty page, because the page leaves a delegated
widget's appearance to the control, and a click reached the page and not the control. The tests found nothing: they
address the controls and never ask what covers them.

## Decision

A picture is put after the last picture and before everything else. §12.7's controls, a note's editor and a clip's
picture stay above, in the order each was added.

## Consequences

The confined GTK window is not affected: its pictures and its controls are in different layers. Qt draws the page in the
controls' parent, and the Windows window has a layer for each.

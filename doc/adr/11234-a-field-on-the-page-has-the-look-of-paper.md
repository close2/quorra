# 11234 — A field on the page has the look of paper, whatever the window's look

Status: accepted, 2026-12-29. Clause: ISO 32000-2 §12.5.6.19. Code: `hosts/windows/Quorra.App/PageArea.cs`, `MainWindow.xaml`, `Controls.cs`.

## The question

The Windows window puts a control of WinUI over each field, and WinUI draws it in the look chosen in Windows. The page stays white. In the dark look a text field was white on white and could not be
seen, and in the light one a faint line at its foot was all there was of it. What look has a field?

## Decision

1. **The page's, which is light.** The layer of the controls asks for the light look for itself, and the lists they open with it. High contrast is the person's own choice of colours and stands above it.
2. **An edge all round**, for text, for a list and for a box with a list: the one WinUI gives a box to tick. GTK and Qt show their own frame there. The colour is written out, since a name would be
   looked up in the window's look.
3. **The rules of a comb take the ink of their box**, and so the page's look.
4. **The title bar follows Windows' look**, as the rest of the window does; left alone it stays light.

## What it costs

WinUI's own menu in a field, and a field's tip, are light in a dark window too: they take the look of what they are opened at.

## Not chosen

*Drawing the fields dark with a light edge*: a dark box on white paper is not what the document shows, and the other windows' fields are not. *The edge the document states in `/MK`*: the control stands for the
widget and no window draws it on the control.

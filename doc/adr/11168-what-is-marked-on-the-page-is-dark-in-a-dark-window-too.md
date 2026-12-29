# 11168 — What is marked on the page is dark in a dark window too

Status: accepted. Session 3475. Amends ADR 0244 on the colour of GTK's selection. Touches ISO 32000-2 §12.5.1 (the focus), §12.9 (the measured path) and Annex O (`highlight`), whose looks the
standard leaves to the program.

## Context

The GTK window washes marked words, matches, the focus and a measured path in the theme's colour for words, since GTK gives a program no accent colour. A dark theme's words are nearly white. A page
is white in every theme. So in a dark window nobody saw which words were marked: a wash of white lay over white paper, and *Highlight* was offered for something invisible.

## Decision

**Where the theme's words are light, marks on the page are drawn in black**, at the same strengths. They look in a dark window as they do in a light one, because they lie on the same paper.

## What it costs

On a page that is itself black a selection is now as hard to see in a dark window as it was in a light one.

## Not chosen

*A blue of our own*, as the window that draws itself has: it is no theme's, and ADR 0244 decided for the theme. *Asking the page how dark it is at each mark*: a picture read back at each frame.

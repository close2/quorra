# 11165 — A bookmark's colour is shown so that it can be read

Status: accepted. Session 3475. Amends ADR [3499](3499-an-outline-row-carries-its-items-colour-and-style.md), its paragraph on black. Clause: ISO 32000-2 §12.3.3,
Table 151 (`/C`).

## Context

Table 151 gives an outline item a colour, "used for the outline entry's text", and black where the file states none. ADR 3499 carried that black into every window. On a dark theme the
*Contents* of nearly every document were then black on nearly black, and nobody could read them.

The table says which colour the text has. It says nothing of what the text stands on, and it was written of a white panel. A panel in a dark theme is the reader's.

## Decision

1. **Black means the theme's own colour for words.** A file cannot say *black* and *nothing* apart in a way a reader sees: the default is black, and a producer who writes it out wants
   ordinary text. In a light theme that colour is black or nearly so.
2. **Any other colour is kept where it can be read**: where its contrast against the panel's ground is at least 4.5 to 1, the figure WCAG 2.1 asks for text of this size.
3. **Where it cannot, it is moved towards white or black**, whichever is the farther from the ground, by the smallest of 255 steps that reaches the figure. A dark blue on a dark ground becomes a
   lighter blue and is still told from a red.
4. **The rule is one function**, `viewer_host::panel::ItemStyle::ink_on`, given the ground as the toolkit has it at that moment: Qt's palette, GTK's theme, this program's own panel. A theme that
   changes while the window is open changes the rows. The C interface goes on giving the file's colour, since the ground is its host's.

## What it costs

A pale yellow bookmark on white is darker than its producer wrote it. A reader who wants the exact number finds it in the file.

## Not chosen

*A white ground behind coloured rows*: a stripe of light in a dark window. *The theme's colour for all*: the producer's red would be lost where it reads well. *Turning the lightness round*: it
changes colours that could be read.

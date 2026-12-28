# 10828 — Lines, boxes, clouds and strokes are drawn with tools that stay in the hand until put down

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §12.5.4, §12.5.5, §12.5.6.6 to §12.5.6.9, §12.5.6.13.

## Context

**Elsewhere.** Acrobat: *Add a comment*, a list with line, arrow, rectangle, circle, cloud, polygon, connected lines, free drawing and an eraser; a
callout has three parts that move one by one [A-draw] [A-callout]. PDF-XChange keeps lines to 15 degrees with Shift and shows a tool's style in a tab
[X-line] [X-styles]. Firefox has a pen with colour, thickness and how strong [O-firefox]. SumatraPDF puts lines, squares and circles from its menu
[O-sumatra].

**How it goes wrong.** One forgets whether a tool is still on, and a click meant for a link draws a box. Each pen stroke is an annotation of its own,
forty for a word.

**Better in a specialised tool.** Bluebeam, for drawings: a tool with its style from a set, a digit key for each [B-chest]. Drawing with a pen:
Preview, Firefox and phones; what they do with strokes is *not found*.

**Ours.** None of these kinds is made. All are drawn, moved and sized (`crates/pdf-model/src/view/comments.rs:737`, `:795`), and the shape of an edit
is there: one more variant beside `Edit::FreeText` (`crates/viewer-core/src/command.rs:1424`).

## Decision

1. ***Draw*** in the Comment heading opens a narrow bar at the edge of the page: line, arrow, box, ellipse, cloud, connected lines, callout, pen, eraser.
   **A tool is used once and goes back**; a second click on it, or its letter pressed twice, keeps it, and it then looks pressed. Escape always puts
   it down. The pointer has the tool's shape.
2. **Drag draws**; Shift keeps 15 degrees or a square; a click without a drag gives the size used last. Connected lines end with a double click or
   Enter, close on the first point.
3. **The pen**: strokes within two seconds and near each other are one annotation. Smoothed for the eye, kept as the points of §12.5.6.13. A real
   pen's pressure sets the width in the appearance. The eraser takes whole strokes; with Alt, parts.
4. **After drawing one can type**: letters typed while a shape is held become its note.
5. **Every shape is written with its appearance** (§12.5.5), so it looks the same everywhere.
6. A **cloud** is a border effect of the clause (Table 169), not a picture of one.
7. Several are undone one by one; a pen group is one.

**Systems.** Pens and fingers: GTK, Qt and Windows give them with pressure; with a pen in use a finger moves the page.

**Beneath.** Eight builders of appearance, small each. **Size:** 4 rounds with all windows; line, box and pen first in 2.

**Scope.** "an annotation added" is what `CLAUDE.md` says a user does. In scope as it stands.

**Left to the owner.** Nothing.

## Not chosen

*A mode for commenting* with its own toolbar set: the page should stay readable while one marks it. *Shapes into the page at once*: 10814 has the
switch.

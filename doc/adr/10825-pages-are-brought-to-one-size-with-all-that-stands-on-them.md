# 10825 — Pages are brought to one size with all that stands on them

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §7.7.3.3, §7.8.2, §12.5.2, §12.5.5, §14.11.2. Stands on 10822.

## Context

**Elsewhere.** *Resize pages*: a paper, a page to copy, a factor or a growth; whether contents, comments and fields grow too; which corner stays
[X-resize]. PDF Arranger in per cent or millimetres [O-arranger], PDFsam Visual by paper [O-visual]. Acrobat's own pages: *not found*; people print to
a new PDF, which loses links and fields.

**How it goes wrong.** Two wishes under one word: the *paper* larger with the content as it is (room for notes), or *everything* larger (A4 to
Letter). Links stay behind in the wrong place.

**Better in a specialised tool.** Print programs show the sheet and the page on it, and the page is dragged to its place.

**Ours.** The printing path scales pages on a sheet and is not a file. No verb of the batch tool resizes.

## Decision

1. ***Page size…*** for chosen pages in the grid and in the Pages heading. The dialogue *is* a picture: the new sheet, the page on it, corners to
   drag.
2. **Two buttons first**: *Make everything fit* and *Only the paper*. The first keeps proportions and centres; what is left over is white.
3. **Sizes**: *like most pages here* first, then A4, Letter and the rest, by the person's own units.
4. **Contents** get one matrix in front and `q`, `Q` round them; the streams are untouched (§7.8.2 lets a page have several).
5. **Everything that has a place moves by the same matrix**: `/Rect` and the points of annotations, their appearances by §12.5.5's own rule,
   destinations with coordinates, all boxes, article beads, measures. Line widths of drawn notes scale with them; the text size of a note not.
6. **What cannot be scaled truly is named**: a scale for measuring (1:100) becomes another one, and its dictionary is changed, or the drawing would
   lie.
7. The same for the batch tool.

**Systems.** None.

**Beneath.** An edit of page objects and their annotations. **Size:** 3 rounds.

**Scope.** No mark is invented; the matrix is a page entry's neighbour. The amendment on assembling could name it: *splitting, merging, reordering,
rotating, extracting and optimising* would gain *resizing*.

**Left to the owner.** That word.

## Not chosen

*`/UserUnit`* for the same effect: many programs ignore it. *Printing to a file*: it loses everything but the marks.

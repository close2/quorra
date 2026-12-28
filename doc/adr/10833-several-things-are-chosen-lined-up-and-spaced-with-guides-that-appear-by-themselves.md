# 10833 — Several things are chosen, lined up and spaced with guides that appear by themselves

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §12.5.3, §12.5.6.2 (`/RT`), §8.3.2. Serves 10810, 10828, 10834.

## Context

**Elsewhere.** Shift or Ctrl and a click, or a drag round; align, centre, distribute, same width [A-align] [F-manual] [N-fields] [T-align]. In Foxit
one of them is the **anchor**, in red, and the others go to it; it is the last one clicked [F-manual]. Nitro and Foxit show green or dashed lines
while one drags [N-text] [F-manual]. Grid, guides pulled from rulers, snapping with a distance [X-grid] [S-grid] [S-guides]. Groups [A-group], locks
[S-lock].

**How it goes wrong.** *Align left* moves the one that was right. A grid that has nothing to do with the page's own lines. FlexiPDF's grid is printed
if it is seen [S-grid].

**Better in a specialised tool.** InDesign's *smart guides* come by themselves when an edge, a middle or an equal gap is near, and take hold
[P-smart].

**Ours.** One annotation is held at a time (`crates/viewer-host/src/annotating.rs`). Measuring has points it can take from the page.

## Decision

1. **Shift and a click** adds, a drag from an empty place goes round, Ctrl+A takes the page's marks when one is held. Things on the page and above it
   can be held together.
2. **The first one chosen is the anchor**, drawn stronger; a click on another held one makes that the anchor. It never moves.
3. **Lines appear by themselves** at edges and middles of what is near, of the page and its margins, *and of the page's own text lines and drawn
   lines*; equal gaps are shown as such. The thing takes hold within four pixels of the screen; Alt lets go.
4. **The bar with several held**: line up (six), equal gaps (two), same width, same height, group. The menu says what will happen in words.
5. **Arrow keys** move by a point, with Shift by ten; numbers for place and size in *more*, in the person's units.
6. **A group** is the clause's group of annotations for marks, and moves as one; things on the page are grouped for the sitting only.
7. **A grid** is a tick in the View heading, for forms, and is never printed or saved. No rulers, no guides one keeps.

**Systems.** Cmd for Ctrl on macOS.

**Beneath.** The hand for one thing made into a hand for many, in `viewer-host`, once for all windows; moves of several as one step. **Size:** 3
rounds.

**Scope.** In scope for annotations.

**Left to the owner.** Nothing.

## Not chosen

*The last chosen as the anchor*: people begin with the one that is right. *Kept guides and grids in the file*, as FlexiPDF: others ignore them.

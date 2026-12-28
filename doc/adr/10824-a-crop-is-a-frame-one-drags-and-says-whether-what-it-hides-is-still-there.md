# 10824 — A crop is a frame one drags, and says whether what it hides is still there

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §14.11.2, §7.7.3.3 (Table 31), §7.7.3.4.

## Context

**Elsewhere.** Drag a rectangle, double click, a dialogue: the boxes, margins, the pages, odd or even, *remove white margins* [A-crop] [X-crop]
[N-crop]. PDF Arranger trims white edges by itself [O-arranger]; SumatraPDF crops to what is marked [O-sumatra].

**How it goes wrong.** Cropping only hides; people learn it from the size of the file, or somebody opens it elsewhere and sees the rest [U-crop].
Nitro's manual says *removes* [N-crop]. With *remove white margins* every page gets its own size and a book jumps.

**Better in a specialised tool.** Photo programs on every phone: a frame with corners, the outside dimmed, *done*; and it can be widened again another
day.

**Ours.** Nothing writes a box. The five are read, and shown as guides by key `b`.

## Decision

1. ***Crop*** in the Edit heading, the page's menu, and `Crop` for chosen pages in the grid. A frame lies on the page's present edge; outside is
   dimmed; what lies beyond the present crop is shown pale, so an old crop can be widened by the same frame. Enter keeps.
2. **A bar**: *this page, chosen, all, even and odd apart*; *trim white edges*, by the **largest** content over the chosen pages so that all stay one
   size; a proportion; a size in the person's units.
3. **On several pages** all are seen through one another, pale, so one sees what a frame would cut on page 212.
4. **It writes `/CropBox`** and nothing else, on each page (it is inherited, §7.7.3.4). Fields, notes and links stay where they are.
5. **After Enter** the bar says *What is outside is hidden, not gone. Remove it…* which goes to redaction with the outside as its region. That is the
   way the forums end up at by trial [U-crop].
6. **The four other boxes** are in *more*, by number, for printers.

**Systems.** None.

**Beneath.** One entry on a page object as an edit; the largest content is a walk over the chosen pages, stoppable. **Size:** 2 rounds.

**Scope.** Like turning, which the line's own text calls no invention: an integer, or here four numbers, that a reader already honours.

**Left to the owner.** Nothing.

## Not chosen

*Cutting the content at once*: it cannot be widened again. *A dialogue first*: numbers are for the few who have them.

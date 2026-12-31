# 11398 — A picture stored again is drawn alone, and a place says whether it is to be seen

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §7.5.6, §8.9.5. Part two of three of [11103](11103-objects-tell-that-a-page-changed-and-pictures-words-and-strokes-tell-where.md), points 3 to 6.
Code: `crates/pdf-difference/src/{look,dots,marks,budget}.rs`.

## Decision

1. **The page is drawn four times**: each version without what lies over it, and with it. By the processor and in one strip, for equal input has to give equal dots.
2. **A picture that stands where one stood is judged by itself**, both drawn alone on nothing. A cover laid over it hides the difference and does not take it away: the cover can be moved. Marks are compared as the renderer is told them (ADR 11395, point 4), and so are
   pictures.
3. **Its places are where the two differ, each grown to the whole sign.** A picture has no words to grow to, and a 1 made a 9 differs in strokes that do not touch. So the ink the changed dots are part of is followed, in either version, up to an inch. Past an inch it is a rule or a
   drawing, and the place stays as large as the change.
4. **Where they differ nowhere, the picture is told as stored again** (`Page::stored_again`), beside the places. The window can say so. It is never *the same*: ADR 11397 says what would not have been found.
5. **Every other place is told whether the drawn page differs there** (`FoundBy::dots`). White words on white do not, and the window has a frame of its own for them. The dots do not move a place's edges, for a drawn edge is a dot wider than its mark.
6. **What differs in the drawn page and in no place is a place.** It ought not to happen. If it does, the marks were not enough, and that is what drawing is for.
7. **A dot is a step of the budget**, and so is an eighth of what a page composites at the least, read off its marks before anything is drawn. A page of ten thousand covers is thus refused and is *cannot say*. The clock is looked at between two drawings; inside one, whoever keeps the time
   raises an interrupt.
8. **Drawn in bands of two million dots**, with three bytes kept for each dot of the page.

## What it costs

A page of a scan with one signature takes about 0.7 s on a busy machine, most of it drawing and reading the picture. The budget is eight times as large as it was, enough for an A0 sheet in all four drawings.

## Not chosen

*Drawing only where marks differ.* It would save the four drawings on a page set anew, and point 6 with them.

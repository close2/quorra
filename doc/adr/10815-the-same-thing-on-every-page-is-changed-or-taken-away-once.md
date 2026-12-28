# 10815 — The same thing on every page is changed or taken away once

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §8.10, §14.8.2.2.2. Stands on 10802, 10810.

## Context

**Elsewhere.** FlexiPDF: hold things, *Copy across pages* or *Delete across pages*, a range, even or odd [S-copyall] [S-delall]. PDF-XChange:
*Duplicate* over a range [X-objects]. In the others, only running heads they wrote themselves [A-header].

**How it goes wrong.** FlexiPDF deletes *whatever* lies in the box on each page, so a picture that reaches into it on page 212 goes too; the manual
advises a copy of the file first. In Acrobat, 2000 pages of running heads are *not detected* and the person is sent to redaction [U-header]; browser
headers on hundreds of files, the same [U-browser].

**Better in a specialised tool.** InDesign has *parent pages*, made so that a header is not copied to dozens of pages by hand: change it once
[P-parent]. A finished file has none, but it often has the next best thing: one form shown on every page, or the same words at the same place.

**Ours.** Redaction finds a text everywhere and by region on chosen pages, each match shown before it is applied. Nothing for keeping and changing.

## Decision

1. **When a held thing has twins**, the bar says *also on 311 other pages*. A twin is the same form or picture object; or the same kind of thing with
   the same look within two points of the same place; for text, also where only a number in it differs. No box takes in what merely lies near.
2. ***Do this everywhere*** repeats what was just done, move, delete, new words, new picture, on the ticked twins, through the list of 10802, where
   page 212 stands with a picture of what is there. One step of undo.
3. **Even and odd pages** are two groups in that list if the places differ, as they do in books.
4. ***Put on other pages…*** copies a thing to a range at the same place, measured from the edge it is nearest to, so it stays in the corner on wider
   pages. It is written once as a form and shown on each page.
5. A twin that is one shared object is changed once, not three hundred times.

**Systems.** None.

**Beneath.** The index of 10810 for many pages, in the worker, on demand and stoppable. **Size:** 3 rounds.

**Scope.** Taking away or moving: as 10810. Copying: content the document already holds, which the first amendment names for *a page composed solely
of* it; this would extend it to a page it was not on.

**Left to the owner.** That extension.

## Not chosen

*A rectangle over all pages*: FlexiPDF's, and its manual's advice shows why. *A search for "headers"*: the program that wrote them left no sign,
except in tagged files, where artifacts say so and are used as a hint.

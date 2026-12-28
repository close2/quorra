# 10826 — A page is swapped for a newer one, or laid over another, and the notes on it stay

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §7.7.3.3, §8.10, §8.11.2, §12.5.2, §12.3.2. Stands on 10823.

## Context

**Elsewhere.** Acrobat: *Replace*, a file, which pages for which; the page's content is new, **links, bookmarks and the like stay** [A-replacepage].
The forums' answer to every hard edit: change it in Word, then replace the page [U-table2] [U-same]. PDF-XChange: *Overlay pages*, a file, pages,
place, size, how strong, a layer of its own [X-overlay]. PDF Arranger pastes a page over or under one [O-arranger]. Bluebeam and others lay drawings
over each other to compare: round 3461.

**How it goes wrong.** Notes stay at their old place on a page that has changed under them. The same thing twice when the new page brings its own
links.

**Better in a specialised tool.** *Not found* for the first; the second is the tool.

**Ours.** `ReplacePage` in place takes the old page out with all it has (`crates/pdf-transform/src/update.rs:195`). A page as a form is not written
anywhere but in the archive.

## Decision

1. ***Replace this page…*** in the menu of a page, or a page dropped **onto** another in the grid (the target lights up as a whole; between two pages
   it shows the line).
2. **Old and new lie over each other for a look**, with a slider, and two ticks: *keep the notes and fields of the old* (on), *take the links of the
   new* (on if it has any, then the old links go).
3. **Notes whose words moved** are found by their words: a highlight goes with its text if the new page has it once; otherwise it stays, and is
   counted: *2 notes may be in the wrong place*, with an arrow.
4. **The page object stays the same**, only its content, resources and boxes are new; so bookmarks and links from elsewhere still arrive, and the
   update is small.
5. ***Lay a page over…***: held on the page by 10810's grips, above or below, on a layer of its own if ticked, for all pages or one by one
   (letterhead: first page, then the others).
6. **A letterhead, a stamp page, a signature page from the same firm** are content some producer specified, taken as they are.

**Systems.** None.

**Beneath.** 1 to 4 on the writer that exists. 5 needs a page written as a form with its resources. **Size:** 2 rounds and 2.

**Scope.** 1 to 4 are assembling. 5 is qpdf's *overlay*, which `CLAUDE.md` names as "**deliberately not in this suite**"; RFC 0009 §5 thinks it worth
an amendment. That sentence would change.

**Left to the owner.** The overlay.

## Not chosen

*Replacing by deleting and inserting*: links then arrive nowhere.

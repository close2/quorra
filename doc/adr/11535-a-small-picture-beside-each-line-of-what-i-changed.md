# 11535 — A small picture beside each line of *What I Changed*, drawn when the line is seen

Status: accepted, 2026-12-31. Builds the picture of point 3 of ADR [10840](10840-the-past-is-a-list-in-plain-words-and-everything-is-in-it.md), which ADR [11280](11280-what-i-changed-stands-under-about-and-each-line-holds-what-can-be-done-to-it.md) left out by name.
Code: `crates/viewer-core/src/step_place.rs`, `crates/viewer-host/src/step_pictures.rs`, and the list of each window.

## The question

A person finds the line they look for faster by seeing the place than by reading what was typed there. What does the picture show, who waits for it, and what may it hold?

## Decision

1. **It shows the page as it was right after the thing was done**, whatever was done since, at half the page's size: 72 by 48 logical pixels, two inches of a page by one and a third. The thing is in the
   middle; where it is larger than the picture, as a field across the page is, the picture begins where the thing does. A thing of which only the page is known has the whole page.
2. **A field says what is in it**, though a window with controls of its own has its page drawn without: no control stands over a small picture.
3. **It is drawn when its line is in sight and never before.** A window says which lines are seen; one picture is drawn at a time, from the top, on a thread of its own, begun when nothing was done and
   nothing scrolled for 150 ms and while no page is waited for. The page on the screen, a page turn and the launch have no part in it: with the list shut there is neither a call nor a timer. When the list
   is left, what is being drawn stops.
4. **What the thread that has the document pays is one replay of the log a picture**, which finds the state of that moment, and puts the present one back; reading and drawing the page happen on the other
   thread over a document nobody changes.
5. **The pictures of a document hold 4 MiB at most**: 303 of them on a screen of one pixel to a logical one, 75 at two, 33 at three, beyond which they are drawn larger and not finer. The ones not seen for
   longest go. GTK, Qt and Windows hold a copy of those in the list for their own drawing, so the bound there is twice that.
6. **A picture goes when its line does.** A line made anew at the same moment after an undo is another line and has its own. The newest line's is drawn again when the document went on by itself, as a
   script does.
7. **A line on a page that is not in the document any more has no picture and says so**: *"Page 9, no longer in the document"*, which everybody reads and a screen reader reads out. A click on it goes
   nowhere.
8. **A screen reader is told nothing of the picture**: the line's own words say what was done and where.
9. **Across the C interface** the caller has the clock, as it has for everything else: it says which lines are seen, and hears whether a picture came and when to say so again. No record of what is owed is
   added for it.

## What this leaves

A window whose document is read in a confined process has no such list yet, and so no picture.

## Not chosen

*The page as it is now*, with the place marked: for a thing taken out or changed twice it shows what the line does not say. *The page before and after beside each other*: two pictures of an inch, in a panel a
hand wide. *Pictures kept on the disk*: they are pictures of a document's page, and the list they stand beside ends with the window.

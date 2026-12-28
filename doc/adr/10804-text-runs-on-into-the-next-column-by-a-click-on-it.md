# 10804 — Text runs on into the next column by a click on it

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §12.4.3, §14.5, §14.7.5, §14.8.2.5. Stands on 10803.

## Context

**Elsewhere.** Foxit: *Link & join text*, click the blocks in order, numbers appear, *Link*; it goes over pages, and what does not fit in the last
block covers what comes after [F-manual]. FlexiPDF the same, and keeps the link in the file if a setting is on [S-flow]. Acrobat, Nitro and PDF Expert
describe nothing of the kind: *not found*.

**How it goes wrong.** The person has to know the order and to do it before editing; a link not kept in the file has to be made again next time.

**Better in a specialised tool.** InDesign shows a red plus sign at the foot of a frame that is too full; a click there loads the pointer with the
rest, and a click on another frame links it [P-thread]. Affinity does the same [P-affthread]. That is the best gesture found: it starts at the
trouble, not in a menu.

**Ours.** Articles, the producer's own chain of columns, are read and followed for reading (§12.4.3, the *Articles* panel). In a tagged file one
paragraph on two pages is one element with two pieces (§14.7.5). Neither is used for editing.

## Decision

1. **Known chains are used unasked**: a paragraph whose tag has pieces in two columns, or an article's beads. The bar says *This paragraph runs on in
   the next column*.
2. **Otherwise from the trouble**: when 10803 finds the frame full, a sign stands at its foot. A click on it, then on another frame, links the two;
   the pointer carries the text that does not fit, so one sees what will land there. Frames of the chain show their order while it is open.
3. **Setting again stops early**, as in 10803: as soon as a line ends where it ended, the later columns and pages are untouched. A chain of twenty
   pages is not set again for one word.
4. **At the end of the chain** the three ways of 10803 stand. No page is added by itself.
5. **The link is kept only as what the standard has a place for**: in a tagged file it *is* the tag. In an untagged one it lasts as long as the
   document is open. Nothing private is written (§14.5 allows it, and other programs would not read it).

**Systems.** None.

**Beneath.** 10803 over several streams in one step of undo. **Size:** 4 rounds.

**Scope.** As 10803.

**Left to the owner.** Whether it is wanted at all in a first editor: the maker of page after page of text has the source file.

## Not chosen

*Guessing chains in untagged pages*: a wrong guess rewrites a page the person is not looking at. *Writing an article thread for the link*: a thread is
for readers, who would then see one.

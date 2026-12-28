# 10820 — Running heads, page numbers and Bates numbers are typed at the edge of the page

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §12.4.2, §14.6, §14.8.2.2.2, §8.10. Reopens the far side of the authoring line drawn in
`CLAUDE.md` and RFC 0009 §5; not built without the owner's word.

## Context

**Elsewhere.** One dialogue in all of them: three fields above, three below, font, margins, *insert page number* and *date*, pages, even or odd, a
preview, settings kept by name, several files [A-header] [X-header] [N-header] [T-header] [F-manual]. Bates numbers are the same with prefix, digits,
first number, over many files [A-bates] [N-bates].

**How it goes wrong.** It covers what is there, on some page nobody looked at. It can be changed only by the program that wrote it [U-header].
Tungsten's numbers have a gap once a page goes [T-pages].

**Better in a specialised tool.** Word processors: one double clicks the margin and types there, on the page, and sees it on all of them. InDesign's
parent pages [P-parent].

**Ours.** Nothing, and by decision: text the producer did not write, laid over pages, is on the far side of the line.

## Decision

If the owner moves the line:

1. ***Running head and foot*** in the Pages heading dims the page and opens three places above and three below **on the page itself**. One types there.
   `#` and a small list give page number, number of pages, page label, date, title, Bates.
2. **It is seen at once on every page**, in the thumbnails too. Pages where it would lie on something are counted, *lies on text on 4 pages*, with an
   arrow to each, and there it can be moved or left out.
3. **Pages**: all, from this one on, even and odd apart (for books: *mirror*), not the first.
4. **Written once as a form**, shown on each page, as an artifact of kind *Pagination* with *Header* or *Footer* (§14.8.2.2.2), so readers aloud skip
   it, and any program, ours first, can find it again. *Change* and *Remove* work on whatever says so, **whoever wrote it**, and on twins of 10815
   where nothing says so.
5. **Numbers follow the pages** when pages are moved, until the document is saved; then it asks nothing and stays true, for the fields are written
   anew at each change of order. Bates numbers never do: they are marks of evidence, and moving a page says so.
6. Several files are the batch tool's.

**Systems.** None.

**Beneath.** 10801 for the font, 10815 for the twins; free text's writer. **Size:** 4 rounds, 1 for Bates.

**Scope.** `CLAUDE.md`: "a watermark stamp *does* (it composes new content over pages)" is why this is outside; the sentence needing a change is that
one, with *except text a person gives for all pages*.

**Left to the owner.** The line. **People look for this more than for shapes or layers**, and firms that number evidence cannot do without it.

## Not chosen

*The dialogue with six fields*: a page is a better picture of a page. *Annotations for it* (§12.5.6.22 is made for it): readers may hide them, and
Bates numbers must not vanish.

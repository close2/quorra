# 11107 — A frame that only looks like a signature is told, calmly

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3464. Clauses: ISO 32000-2 §12.7.5.5, §12.8.1.
Built by ADR 11428; what each leaves open stands in it.

Corrects ADR 10925, point 6, and ADR 10900, point 1.

**Built** (ADR 11428): points 2 to 7. Points 1 and 8 are not: the rate has not been measured, so the line above the page says nothing of a drawing.

## Context

**Elsewhere.** Nothing is said. Of 19 who used a browser that checks nothing, 7 thought it had checked [H-human]. A signing service explains on a help page that its
picture is no signature.

**How it goes wrong.** A drawn box with no signature behind it deceived 35.0 % at first and 29.9 % after thinking. Those not deceived often missed a banner,
or found that a click did nothing [H-human]. The authors advise that a viewer say when it did not check.

**Better in a specialised tool.** None found.

**Ours.** Silence about all of the made documents that have a drawn frame and no signature.

## Decision

1. **Where a page looks signed and the file is not, the line says**: *This file holds no digital signature. What looks like one on page 1 is part of the page.* In grey, with a
   dashed ring: no warning, no blame.
2. **In the strip a dashed plate**, *No signature here*, tied to the frame. A click: *This is part of the page. It may be the picture of a signature made in another file, for
   example before it was printed or put together with others. Whoever sent this can send you that file.*
3. **Beside a real one it is amber**: *Signed by Anna Berg, and by nobody else. The frame with "Jonas Vale" on page 1 is part of the page.*
4. **What counts as looking signed**: a line of text that begins with the phrase the usual programs print, in the languages we know, with no signature's box
   there; or an empty signature field that has a picture. A sentence that speaks of signing does not count. Words of our own document language are no
   condition: the list is one table, and a missing language means silence.
5. ***Is this signed?*** is in the menu of every document and always answers, for a scan too: *If you see a signature written by hand, it is a picture: it
   may be genuine, and this program cannot check it.*
6. **Never** *fake*, *forged*, *false*.
7. **A link on the frame is not followed** by the click that opens our card; the card names its address.
8. **The rate of wrong notices is measured before it is on**, over the corpus: pages told as looking signed, read by eye. In the made documents it was none. If it
   is above one in a hundred of those told, the unasked line goes and point 5 stays.

**Systems.** As ADR 11102. **Beneath.** The text of pages already interpreted, never of pages nobody looked at. **Size:** 2 rounds, one of them measuring.

**Scope.** In scope. **Answered** (`doc/questions/A2948`). Yes: told once, in calm grey, after a round has measured how often it comes up on real files.

## Not chosen

*Silence* (10925's first form): a third of the people asked was deceived by a box with nothing behind it. *A warning in red*: most such files are honest prints. *Recognising drawn signatures by picture*: it
would guess about people's handwriting.

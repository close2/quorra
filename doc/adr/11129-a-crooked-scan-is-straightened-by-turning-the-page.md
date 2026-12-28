# 11129 — A crooked scan is straightened by turning the page, not by painting the picture again

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3468. Clauses: ISO 32000-2 §7.7.3.3, §8.3.4, §12.5.2. Stands on
ADR 10952.

## Context

**Elsewhere.** iLovePDF, Sejda and OCRmyPDF turn sideways pages upright and straighten crooked ones, the first together with recognition
([`online-tools.md`](../products/online-tools.md)). iLovePDF also flattens a page that was photographed bent.

**How it goes wrong.** The picture is drawn anew and packed again, so every straightened page loses a little and often grows. White corners appear. A page that was meant to be aslant is "mended".

**Ours.** Pages turn by quarters (`pages`). Nothing measures how crooked a scan stands.

## Decision

1. **Two things, told apart.** *Sideways or upside down* is mended by the page's `/Rotate`: one number. *Crooked by a few degrees* is mended by a turn of the coordinate system before the page's own
   painting: the picture's bytes stay as the scanner wrote them.
2. **Everything on the page turns with it**: recognised text, notes, links and fields get their places by the same turn. A field or a note whose box cannot stand aslant takes the upright box around its new place.
3. **The angle is measured on the picture** by the worker that recognises text (ADR 10952), which needs it anyway. Under a quarter of a degree nothing is done; over ten degrees it is said and left alone, since
   that is seldom a scanner's slip.
4. **It is asked, not done**: *Pages > Straighten Scans…* and a tick in the line of 10952. It shows the page before and after, lists the pages it would leave alone, and is one step of undo.
5. **Only pages that are one picture** (with or without text under it). A page a program made stands as its maker set it.
6. **Command line**: `pages --straighten`, with the pages and angles in the report.

**Systems.** None.

**Beneath.** The writer for a turn before a page's painting is the one ADR 10825 needs for page size. **Size:** 2 rounds, after 10952 (stage 9).

**Scope.** No mark is added: the producer's painting is set in another place, as rotation does.

## Not chosen

- *Flattening a bent page*: the picture would have to be painted anew by a guess at the paper's shape. Telephones do it when they take the picture.
- *Making the paper white* or black and white: it throws away what the scan shows, and nobody can check what went.

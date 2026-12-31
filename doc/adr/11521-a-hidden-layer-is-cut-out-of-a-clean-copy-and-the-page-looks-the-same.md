# 11521 — A hidden layer is cut out of a clean copy, and the page looks the same

Status: accepted, 2026-12-31. Builds the tick *Without hidden layers* of ADR [10842](10842-save-keeps-the-document-a-clean-copy-forgets-what-was.md) point 3 and answers ADR
[11330](11330-a-clean-copy-is-asked-for-in-one-dialogue-and-made-in-the-worker.md) point 3. Clauses: ISO 32000-2 §8.11.2.2, §8.11.3.2, §8.11.3.3, §8.11.4.3, §9.4.4, §14.7.5, §14.9.3 to §14.9.5, §7.7.3.4. Code: `pdf_transform::clean::layers`.

## Context

A layer that is off is in the file whole. Whoever sends the file sends it too, and one click shows it. A section of hidden content cannot simply be cut away: §8.11.3.2 hides what it marks and has its other operators take effect, so a
font, a colour or a clip set in it holds for what is seen afterwards.

## Decision

1. **Hidden is what nobody is shown at the opening**, on the screen or on paper, by the document's own configuration. A layer that only a print shows stays, and so does one whose usage names a magnification.
2. **What marks goes, what sets stays.** Paths, strings, pictures, shadings and forms go. A path that also clips is ended without paint. A `q` and its `Q` that both stand inside go with all between them.
3. **A string that goes leaves its distance** where another follows it on its line, as one `TJ` number worked out from §9.4.4's equation. The width of what was there can be read from it, as after a redaction, and it is written only where the next
   word would move. Where the distance cannot be worked out (no font stated, a font that writes downwards) and is needed, no copy is made, and the page is named.
4. **A font or colour set in it and used by nothing seen goes too**, and so do the entries of the resources that only hidden marks named, also where a node of the page tree states them for all pages.
5. **Annotations on it go with their fields**, their windows and the answers to them.
6. **The structure loses what stood for it**: an element without content goes; one that lost a part, and every one above it, loses its replacement text and its descriptions.
7. **Its name goes from everywhere**. What stood beneath it in the list of layers takes its place. A membership dictionary that named it is written as it answers with that layer off for good, so the layers that stay switch as before.
8. **The copy is read again**: the same search is made in it, and what it finds is said as *still there*.

## Checked by

`crates/pdf-transform/tests/hidden_layers.rs`: one page with every case, searched whole and compared as a picture by `raster_compare`, with the shown layer on and off; and every document of the pdf.js corpus that has layers.

## Not chosen

*Dropping the layers and keeping what is shown as plain content*: a layer that is on is the reader's to switch off. *Invisible text in place of the string*: it keeps the words.

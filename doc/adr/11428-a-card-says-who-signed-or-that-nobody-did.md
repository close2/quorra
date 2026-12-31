# 11428 — A card says who signed, or that nobody did

Status: accepted, 2026-12-30. Builds ADR 11107, points 2 to 7, and the card of ADR 11106. Clauses: ISO 32000-2 §12.7.5.5, §12.8.1, Table 255. Code: `crates/viewer-host/src/signature_strip/card.rs`,
`crates/viewer-core/src/signature_marks.rs`.

## The question

A person presses a box that says *digitally signed by*. What do they read when it is a signature, what when it is a drawing, and what does the program say of a drawing before anybody presses?

## Decision

1. **The card is the box a comment is read in** (ADR 11354), with other words: one box in a window, one way to close it, one place that is read aloud. Its head is the name alone, since the head is one line and is
   cut where it is long.
2. **For a signature** it says whose name the certificate has and when it was signed, then what the panel says of it, then that whatever stands in the box was drawn by the document. One button shows the document as it
   was signed.
3. **For a drawing** it says that this is part of the page, that it may be the picture of a signature made in another file, and that whoever sent this can send that file. A picture in an empty signature field is told as
   what it is: a place where nobody has signed. The words *fake*, *forged* and *false* are nowhere.
4. **What looks signed** is one of two things. A line of text that begins as the usual programs begin it, in nine languages, with no signature's box there. Or a signature field that holds no signature and
   whose appearance draws a picture. A sentence that speaks of signing begins otherwise and is not meant. The lines beneath the first belong to it, up to seven, and give the name.
5. **Beside a real signature the dashed plate is amber**, and grey where nothing is signed.
6. ***Sign > Is This Signed?* always answers**, for a scan, for a document whose signatures are still being checked, and with the layer off.
7. **A link in such a place is not followed by the click that opens the card.** The card names the address, so that a person sees where a drawn signature wanted to send them.
8. **Pages nobody looked at are not read for this.** The words are taken from pages as they are shown, so the answer is about those, and grows with them.

## Not done: the line above the page

ADR 11107, point 8, asks for the rate of wrong notices over the corpus before the line above the page speaks unasked. That measurement was not made here: it is a walk over the corpus, and another one was running. So the
line says nothing of drawings. What a person meets is the dashed plate, and the answer when they ask. The plate stands unasked too, but it takes no line of the window, warns of nothing, and lies beside the words it
speaks of, where a wrong one is seen to be wrong.

The card does not say yet where `/Name` differs from the certificate (ADR 10908).

## Not chosen

*A card of its own*, beside that of a comment: two boxes that close in two ways. *The link followed and the card shown*: a page could take a person away at the moment they ask whether it is genuine.

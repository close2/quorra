# 11739 — What a smaller copy announced is told to the worker that compares it

Status: accepted and built; on Windows with the page of round 3563, which draws the same rows. Session 3565. Carries out point 5 of ADR 11054 for ADR 11056.
Code: `crates/pdf-difference/src/beside.rs`, `crates/pdf-difference-worker/src/two.rs`, `crates/viewer-host/src/smaller.rs`, `crates/viewer-host/src/before_and_after.rs`.

## Context

In the archive's third step a loss names its pages, so a page is announced or it is not. *Make Smaller…* says one thing of every picture in the document: it gets fewer
dots. If that announced every page, a letter that was lost would pass as announced; if it announced none, every photograph would be called a fault of this program.

## Decision

**What was announced goes with the question, page by page** (`Expected`): nothing; anything, as a loss of the archive says it; or *fewer dots*, in the pictures or, on a
page that was drawn as a picture, in everything, and with or without their colour. The worker answers with the places that are different and, apart from them, those that
go beyond it. The list, the row that counts the faults and the sentence of a page are the archive's, through the same code.

**Fewer dots are what still looks the same from a little further off.** A place goes beyond them where

- the mean of a square of *six points* moves by an eighth of the way from black to white too. The main stroke of a letter of eight points is an eighth of that square, so a
  letter that is gone is found, and so is a picture that is another one. The edge of a picture shifts by half a new dot at the most, which at 110 to an inch is a twentieth
  of it; or
- the page *without its pictures* is different there by the rule of ADR 11693. Letters and lines over a picture are held to what they were always held to, whatever became
  of the picture beneath.

Both are drawn only for a page on which something is different at all.

**The file that is chosen is compared, as soon as it is there**, *Lose nothing* too: that it loses nothing is a claim, and this is its check. Another way is another
comparison. *Stop* stops both, and *Choose Where…* waits for neither.

**The row that counts the faults opens the first of them**, and from there one goes through those pages alone. The list ends at a hundred pages, and a fault behind them
had no row.

## What it found

35 documents of a web crawl, between 0.3 and 3 MB, 512 pages, each made the three ways: nothing was different in *Lose nothing*, 4 pages in *Good for the screen*, 41 in
*As small as can be read*, and none went beyond what was announced.

## Not chosen

- *The boxes of the pictures, and everything in them announced*: a scan is one picture, and what matters in it is its letters.
- *A share of the dots in per cent*: ADR 11693 says why.
- White letters over a picture are not seen on the page without pictures, and are found by the larger square alone. Drawing the page on black as well would find the
  rest of them, and cost a fourth pair of drawings.

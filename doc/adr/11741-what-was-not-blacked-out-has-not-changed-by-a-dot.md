# 11741 — What was not blacked out has not changed by a dot

Status: accepted and built, in every window. Session 3565. Carries out point 5 of ADR 11054 for ADR 10954. Clauses: ISO 32000-2 §12.5.6.23, §12.8.1, §9.6.4, §10.7.5.
Code: `crates/pdf-difference/src/beside.rs`, `crates/pdf-model/src/view/redaction.rs`, `crates/viewer-host/src/blackout/seen.rs`.

## Context

A person who blacks out a letter gives the new file away. They look at it first, and what they look for is whether the boxes are right. What they cannot see is a line that
moved by half a dot, a letter that went with its neighbour, or a rule of a table that came back grey.

## Decision

1. **The file is made before its place is asked for**, in the dialogue of ADR 11451, which is now the dialogue of rows that *Make Smaller…* and the archive have. Under the
   words stand the pages that look different, and each can be looked at as it is now and as it will be.
2. **Every page is held against the earlier one dot by dot** (`Expected::BlackedOut`), also one without a mark. A dot that is four of 255 steps lighter or darker and lies
   outside what had to go is a fault of this program, and the row says so: *On 1 page something else changed too*.
3. **What had to go is reckoned from the document as it was**, and not from what the removal says of itself: the boxes; a letter and an annotation that one of them cuts, whole,
   since what was left of it could be read; the samples of a picture that a box touches; and a signature's box wherever it stands, for the new file has no signature (§12.8.1).
   What a letter paints is found by the origin its outline is placed from. Its box ends at the advance and at the font's reach, and a wide accent or a slanted letter does not.
4. **A drawing that a box cuts may end within one dot of where it did.** What is left of it is written as the area it covers, and a line under stroke adjustment (§10.7.5) was drawn
   to whole dots. Such a dot has to be as light in either drawing as something beside it in the other, so a line that is gone is found. What a letter paints on such a drawing is held
   to every dot.
5. The frames a window draws round a mark are no part of the earlier page.

## What it found

Over 125 documents of a web crawl, each marked at random on up to three pages, with boxes that cut letters, rules, pictures and frames: 123 were made, and two refused
by name. What it found first, and what was mended for it:

- half of the documents were refused for their spacing (ADR 11740);
- a wide line was cut into pieces though no box came near it, because its reach was reckoned by the longest mitre its limit allows. It is now reckoned by the line's own outline, and a
  shape no box reaches stays in the producer's words;
- the rules of a table came back grey and twice as wide where a box crossed them (ADR 11742).

After that nothing outside the boxes was different on any page.

## Not chosen

- *The rule of ADR 11397, a mean over squares*: it is made for two versions that a program wrote anew, and passes what is fainter than an eighth of the way to black. Here the same program
  draws the same letters, and there is nothing to forgive.
- *The list of what went, as the removal reports it*: the look is there to find where the removal is wrong.

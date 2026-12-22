# 9764 — An element is read in its own order, and a line runs in any direction

Status: accepted. Answers review 3215's A08 and A09.

## Context

**The order.** ISO 32000-2 §14.8.2.5.1 has logical content order "defined by a depth-first traversal of
the document's logical structure", and an element's `/K` is an array. The name and the lines of an
element sorted its items by where they stand in the page's own text, which is the order the page drew
them: the order the clause sets logical order apart from. A paragraph whose `/K` is `[1 0]` was read
backwards.

**The line.** A caret's line was found by measuring each glyph's gap from the one before along the
display's horizontal, left to right. Right-to-left text, vertical writing and text turned on the page each
failed the measure at every glyph, so every character was a line of its own and a screen reader's *next
line* moved one character.

## Decision

1. An element's own items are named, spoken and laid into lines in the order its `/K` gives them, each
   once. Its *shapes* stay in drawing order: a place has no reading order.
2. Where an item stands on the page before the one it follows in the element, and neither brings
   whitespace, one space is spoken between them. The page's text holds each separator against its
   neighbour on the page, and that neighbour is another one here.
3. A glyph's gap is measured along its own baseline, and the foot of the line square to it.
4. The first step that leaves a glyph says which way the line runs: onward or back. A right-to-left
   line may also step onward, because numbers inside it run left to right.
5. A line runs down the page where its glyphs were shown in §9.7.4.3's vertical writing, which the text
   layer now states of each code (`Placed::vertical`). No box shows it: single-spaced lines of one
   character each stand as close under one another as the glyphs of a vertical column do.

## A choice, and what it costs

The standard states no line breaks; what a line is here is this reader's reading of where the glyphs
landed. A number wider than its line is high, inside right-to-left
text, ends the line at its far side.

Sequences a page drew in its own order are read as before.

# 10699 — Places are passed over only where they tell nobody anything

Status: accepted. Session 3441. Review 3440's C02. Clauses: ISO 32000-2 §12.5.6.23, §8.5.4, §8.9.5. Replaces decisions 2 and 3 of ADR 10636.
Code: `redact/kept.rs` (`say_nothing`, `Lines`, `Looks`).

## Context

A clip or the place of a plain picture stays when what filled it goes. ADR 10636 counts such rectangles and names more than three, but for
those that are a picture's tiles or a table's cells. Its test for a table was that every column meets every row in one. A bar code printed
twice, one above the other, passes it, and every bar can be read back.

## Decision

The exception is derived from what a person could read from the places that stay. There are three ways, and each is asked:

1. **Which places there are.** A matrix code or a letter leaves some out. So there must be one wherever a column meets a row.
2. **How wide the columns and rows are, and how far apart.** A bar code says all it says by that. So there are at most three of them, or all
   have one width and one distance, but for the first and the last, which an edge may cut.
3. **What the file still says of the mark in each**: the colour it was filled with, and which picture was drawn. Black and white squares
   are read back from the colours alone. So all have one colour, and one picture, or each a picture of its own.

Where all three say nothing, no line is owed. Everything else counts toward the line of ADR 10636.

## Not chosen

Asking that neighbouring columns touch. A bar code whose white bars are drawn too has columns that touch.

## What it costs

A table with more than three columns of different widths, or with rows of two colours, has a line that it did not need.

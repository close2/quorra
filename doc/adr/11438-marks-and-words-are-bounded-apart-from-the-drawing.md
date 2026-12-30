# 11438 — Marks and words are bounded apart from the drawing, and marks are filed by where they stand

Status: accepted, 2026-12-30. Clauses: none; no clause says how two pages are compared. For [11103](11103-objects-tell-that-a-page-changed-and-pictures-words-and-strokes-tell-where.md), points 3 and 6.
Code: `crates/pdf-difference/src/marks.rs`, `Budget::for_what_is_held`.

## Context

A map has a hundred thousand equal marks. Where all of them moved by a point, each was held against every equal one of the other version: 10 thousand million steps. The budget ended first, and the page was *cannot
say*, although a look at the two pictures shows the change at once.

## Decision

1. **A mark is looked for among those that stand in the same square of a point**, or in one beside it, for a mark may lie on an edge. Marks that stand elsewhere are not the same mark (ADR 11395), so nothing is
   lost. 14 400 equal squares that all moved by a point now give their places: the test that writes, draws and compares both versions, unoptimised, ends in under four seconds (`a_dense_page_that_moved_as_a_whole_gives_its_places`).
2. **What marks and words may spend is an eighth of the budget, and apart.** A file can still be written so that thousands of marks stand in one square. Then that part ends, and the page is drawn with the rest
   and gives its places by its dots; it is *cannot say* beside them, because the marks and words were not compared to the end.

## Not chosen

- **To draw first and hold marks against each other only where dots differ.** White words on white paper differ in no dot, and are one of the things a person has to be told of (ADR 11105).
- **To sort the marks.** Two versions differ in the order of their marks and that is a finding; a sorted list has lost it.

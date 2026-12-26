# 9983 — One document has one count of decisions

> **Amended by ADR 10288**: a row the count leaves without its picture is refused with those words.

Status: accepted, 2026-12-24; built in `decisions.rs`. Context: ADRs 9870, 9901, 9921; finding 3277-C07.
Tests: `tests/archive/redrawn.rs`
(`the_conversions_that_look_for_a_font_and_the_pictures_inside_them_share_one_count`), `decisions.rs`.

## The question

Three searches decide a document over and over: which fonts to write from their outlines, which pages the
picture leaves unanswered, and which pictures can be given back. Each had a bound, and they nest, so the
bounds multiplied. Eight fonts asked for 187 decisions of one document.

## Decision

1. **One count, 96, is shared by the whole conversion**, and the report states how many were taken.
2. **A trial leaves 32 for the file itself.** A search for a better file may not spend what the file needs to
   be written at all.
3. **A search that runs out stops where it is** and what it found stands. It costs a font or a page kept in a
   weaker way, never the document.

## Cost

A document with many fonts of its own and many faults may keep a page as a picture that a longer search would
have spared, and the report's sentence says which it did not weigh.

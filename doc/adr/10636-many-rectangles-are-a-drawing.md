# 10636 — Many rectangles are a drawing

Status: accepted. Session 3420. Review 3418's C02. Clauses: ISO 32000-2 §12.5.6.23, §8.5.4, §8.9.5.1. Amends decision 4 of ADR 10538. Code:
`redact/kept.rs`, `redact/painting.rs`, `redact/shading.rs`.

## Context

A clip that is one upright rectangle was not named, because it says where something was and not what. A bar code written as a clip and a
large fill for each bar loses its fills and keeps every clip. The bars can be read back from them. The same is true of a bar code drawn as
one small picture for each bar: the samples go, and the picture's place stays.

## Decision

1. **Rectangles that gave what was marked its shape are counted, and more than three on a page are named**, in one line for the file with
   their number. Such a rectangle is a clip that a region crosses and that a path or a shading fills from side to side, or the place of a
   picture that lost samples. Three, because a digit made of bars takes four or more, but for the 1 and the 7.
2. **The tiles of one picture are not counted.** Producers write a scan as strips. The places count as tiles where they fill the box
   round them, and all are of one size but those at an edge.
3. **Text is not asked about.** Many producers clip each run of text to a box about as large as the run, so the line would be at nearly
   every redaction of a few lines of text, and the box of a word tells no word.

## Not chosen

Counting every clip rectangle that crosses a region. A page of text in frames has many, and they bound its marks and did not shape them.

Cutting the clips, which is finding 3406-N01 and stays open. This is what the report says until then.

## What it costs

A page on which four photographs are marked gets the line, though it says little there. A bar drawn as many thin strokes in one clip, each a
path of its own, does not count, nor does a bar made of a character. Numbers left in `cm`, `Td` and `Tm` before a mark that was
removed say where it stood, and are not named (finding 3420-N01).

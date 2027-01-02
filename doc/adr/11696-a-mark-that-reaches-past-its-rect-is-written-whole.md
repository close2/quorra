# 11696 — A mark that reaches past its `/Rect` is written whole

Status: accepted and built. Session 3559.
Clauses: ISO 32000-2 §12.5.5, §8.10.2, §12.5.6.5, §12.5.6.7 to §12.5.6.10, §12.5.6.13; ISO 19005-2 section 6.3.3.
Code: `crates/pdf-model/src/appearance/reach.rs`, `crates/pdf-archive-convert/src/prepare/annotations_and_attachments.rs`.

## Context

An archive needs an appearance stream for every annotation, so the converter writes the one this program draws. A line, a drawing by hand, a polygon and a mark on words
state their geometry on the page (`/L`, `/InkList`, `/Vertices`, `/QuadPoints`), and files exist whose `/Rect` does not hold it. A window draws them where their clause
puts them. The form that was written had `/Rect` as its `/BBox`, to which §8.10.2 clips it: highlights, arrows and drawings were cut, or gone altogether, and nobody was
told.

## Decision

**The box that is written holds the marks.** Where a construction of these kinds paints past `/Rect`, the form's `/BBox` and the annotation's `/Rect` are both made as
large as the two together. Both, since §12.5.5 maps the one onto the other: a larger box in the old rectangle would be the mark made smaller.

**How far it reaches is read from the content that was constructed**: its paths, their control points and half the width of their lines, with room for the corners and
ends that the line's own joins and caps add.

**The widget, the note and the other kinds keep their `/Rect`**, which their clauses make the frame.

## Not chosen

- *A loss that is announced*: nothing has to be lost.
- *A larger `/BBox` alone*: it shrinks the mark.

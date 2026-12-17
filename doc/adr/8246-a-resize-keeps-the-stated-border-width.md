# 8246 — A resize keeps the stated border width, radii and dash pattern

Session 3005. Status: **accepted and built** (nothing to change in `crates/pdf-model/src/view/comments.rs`'s
`placed`, which never mapped them; held by `tests/shown_annotations.rs`'s
`a_resize_keeps_the_stated_border`). Context: ADR 8166 (its cost), ADR 0674 (a border as wide as its
rectangle). Clauses: ISO 32000-2 §12.5.4 (Table 168), §12.5.2 (Table 166), §12.5.5 (Algorithm 8.1).

## The question

ADR 8166 maps every entry that *places* an annotation through a resize, and left Table 168's `/W` and
Table 166's `/Border` as stated. Does a resize owe them a scale?

## What the clauses say

- Table 168: `/W` is "The border width in points", and `/D` is a dash array "in the same format as in the
  line dash pattern parameter of the graphics state", whose lengths are user space units (§8.4.3.6).
- Table 166: `/Border` is "the horizontal corner radius, vertical corner radius, and border width, all in
  default user space units".
- Table 166: `/Rect` is the annotation's location "in default user space units".

So every one of them is a **length in the unit `/Rect` is stated in**, not a share of the rectangle. A
resize changes where the annotation is and how large it is; it does not change the unit, so a width of
three points is three points in the new rectangle as in the old. This is derived, not chosen.

§12.5.4's one sentence that ties a border to its rectangle — "If present, the border shall be drawn
completely inside the annotation rectangle" — is kept at every width by the construction, which covers a
rectangle no wider than its border whole (ADR 0674), so no new rectangle is refused for its border.

## What stays as ADR 8166 left it

Where the annotation has an appearance stream, §12.5.5's Algorithm 8.1 scales what it draws, the stroke
included; the stated width then describes what a reader that constructs the appearance would draw, which
is what it is for. Rewriting the width to match a stroke a non-uniform map has made elliptical would state
a number no clause asks for.

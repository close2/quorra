# 11613 — An annotation's blend mode goes into its appearance

Status: accepted, 2027-01-01. Built in `annotation_blends.rs` and `lowering.rs`. Supersedes ADR 6870 where it
keeps another mode than `Normal` refused. Clauses: ISO 32000-2 §12.5.5 and Table 166; ISO 32000-1 sections 11.4.4, 11.4.8, 11.6.3, 11.6.6 and
12.5.5; ISO 19005-2 section 6.1.2. Tests: `tests/archive/annotation_blends.rs`.

## The problem

PDF 2.0 gives an annotation a `/BM`. A file written at PDF/A-2 is a PDF 1.7 file, whose reader knows no such key and paints a
highlight in `Multiply` as an opaque bar over the text. The key was kept, at the loss `later-construct`.

## What can be done, by what each costs

1. Keep the key. A PDF 1.7 reader draws the page otherwise.
2. Take it off. Every reader does.
3. A picture of the page. The text and the annotation go.
4. The appearance blended into the page's content. The annotation goes.
5. **Write the mode where PDF 1.7 has one: in the appearance.**

## Decision

The fifth. The appearance written is a form that sets the mode in a graphics state and paints the producer's appearance; the
annotation states no `/BM`.

It draws the same, by the clauses and not by comparison. ISO 32000-1 section 12.5.5 makes an appearance without a `/Group` a non-isolated, non-knockout
group, painted in `Normal` over the page. Inside a non-isolated group the one element is composited with the page behind it, and
§11.4.8 takes that backdrop out of the result again before the group is painted. So what is seen is that element blended with the
page by its mode, which is what §12.5.5 of ISO 32000-2 asks.

- The producer's appearance has to be one group there, as it is for an annotation. One that states a transparency `/Group` is. Any other is painted inside a second
  form that states one, or its marks would each be blended with the last.
- `/N`, `/R` and `/D` and every state of each are written so, and an appearance this conversion constructs is too.
- The producer's stream keeps its number, so every other rewrite of it goes on as before.

A link without an appearance keeps the key and the loss: its border is the reader's to draw. So does an
appearance whose box is not known, and a mode no standard defines.

## Cost

One or two small forms for each appearance and mode. This reader rounds a group's result to 8 bits, so a sample may be one
level from the source's.

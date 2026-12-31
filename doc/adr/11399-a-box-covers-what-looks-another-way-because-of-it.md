# 11399 — A box covers what looks another way because of it

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §12.5.5, §12.7.5.5. For [11104](11104-every-signature-that-holds-is-a-baseline.md), point 5: a later person's box lights nothing unless it covers signed content.
Code: `Compared::is_covered` in `crates/pdf-difference/src/dots.rs`; `On::AnAnnotation::covers_drawing`.

## Decision

**A place that lies over the page covers something where three things hold of a group of dots**: the earlier page showed ink there, the page with everything on it looks another way there now, and the page beneath it does not.

- *Ink* is what stands apart from the paper by the eighth of ADR 11397. The paper is the shade most of the place has. So the empty part of a scan, whatever its grain, is not covered by a box laid on it, and an amount in the same scan is.
- It is told beside `covers_words`, which goes by the words' boxes and stays as it was: it also knows of words nobody can see.

## What it does not say

- **A signature across a ruled line covers the line where its strokes cross it** in another colour. That is true and hardly worth a word; the window that lights such places decides, and it has the place's size.
- **Of what lay over the page before**, an earlier signer's box above all, nothing is said yet: ink is the page's own. A box over another's box is a place of its own all the same.

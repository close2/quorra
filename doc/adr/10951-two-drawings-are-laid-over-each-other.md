# 10951 — Two drawings are laid over each other

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Acrobat has a document type for scans and drawings, compared by pixels [A-compare]. Bluebeam sells overlaying from its Core
edition up [B-price]; its help could not be read. SumatraPDF shows the old state in red and the new in blue, so what is unchanged is dark, and aligns
the two by a pair of points in each [S-compare]. It goes wrong when the sheet has moved a little: then everything differs.

**In special tools.** diff-pdf lets a person push one page over the other with the arrow keys, and shows only the left or only the right one while a
key is held [Z-diff-pdf].

**In ours.** Nothing in the window; both pages can be drawn at one scale (`crates/pdf-transform/src/render.rs:155`).

## Decision

Yes, as a second way of looking inside the comparison of ADR 10950 and not as a feature of its own.

1. In a comparison, **Lay over each other** puts the newer page on the older, red and blue, with the two names in their colours in the bar.
2. **Align**: click a point in the old one, the same in the new, then a second pair. Arrow keys nudge.
3. A slider goes from only old to only new.
4. A person who sees red and blue badly can choose other colours; the slider needs none.

**Beneath the window.** The blending is the window's own, over two finished pages; nothing about either document changes. `quorra-draw` composes it.

**Scope.** None of `CLAUDE.md` needs to change: what is shown is not written.

**Size.** Two rounds after ADR 10950.

## Not chosen

- Writing the overlay as a PDF, which SumatraPDF does: new marks over a producer's page. A picture of it can be copied (ADR 10964).
- Clouds drawn around differences by themselves, as in dearer editions: a mark somebody has to answer for should be put there by a person.

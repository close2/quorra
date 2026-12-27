# 10450 — An object drawn twice is cut at the placement that was marked

Status: accepted. Session 3380. Audit 3271's N3; review 3251's L01 and L02. Clauses: ISO 32000-2 §12.5.6.23, §8.9.5, §8.10.1, §8.7.4.
Extends ADR 1363 and ADR 9964. Code: `redact/placements.rs`, `forms.rs`, `located.rs`, `images.rs`.

## Context

§12.5.6.23 removes "all content identified by the redaction annotation". An image, a form or a shading is stated once and shown at every
placement. Forms had a copy per placement. An image did not: the cleared samples were the union over the placements, so the picture that
nobody marked lost what the marked one lost. A shading's data had one answer for a page, so a second placement could keep what the region
covered there. Four tests written first failed: images, masks, shadings under two placements, and one shading cut at two.

## Decision

1. **Each placement is written with what it asks to lose.** Placements that ask the same share one copy.
2. **The producer's object stays only for a placement that the region misses.** Where every placement is cut, the first edit takes the
   object's own place, so that nothing of the original is left.
3. **A page is walked until its notes give back the plan it ran under.** A copy's new name is an edit of the form that names it, which may
   divide that form in turn. A page not settled in 8 walks is refused by name.
4. **A mask goes with the picture that names it.** Two pictures of one mask have a mask each once one is cut.
5. **A stream that the walk does not enter counts as a placement it missed**: a repeated or untouched tiling cell, and a Type 3 glyph
   description. What its own `/Resources` reach is kept for it.
6. **A cell's stream is not rewritten**, so a cell cannot name a copy. A cell's placement takes the object's own place where one may;
   otherwise the page is refused by name.
7. Images, forms and shadings have 64 copies each on a page, the bound that forms had.

## What it costs

A page is walked at least twice, and once more for each level of forms that a copy divides. A description that names an object by the
page's resources rather than by its font's own is not read for what it draws; the object's original may then be missing for it. Table 110
asks a Type 3 font to state its resources.

A mark painted later may cover a kept placement whole. The report does not name the original then: what a later mark hides is not measured.

## Not chosen

Clearing the union and saying so. It destroys content that nobody identified.

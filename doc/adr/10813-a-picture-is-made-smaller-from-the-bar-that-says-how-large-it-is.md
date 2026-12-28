# 10813 — A picture is made smaller from the bar that says how large it is

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §7.4.8, §8.9.5, §8.9.6. Follows ADRs 2138 and 2139; owes what `doc/todo/57` calls `downsample=`.

## Context

**Elsewhere.** *Recompress images*: pages, kinds, method, quality, limits, a preview [X-recompress]. FlexiPDF does it for chosen pictures or the whole
document and can also drop what a clip hides [S-resample].

**How it goes wrong.** A dialogue with fourteen settings, for the wish *this file is too large to send*. What was gained is seen after saving.

**Better in a specialised tool.** PDFsam Visual has one slider for the whole file [O-visual].

**Ours.** Quality for the whole document in the batch tool, encoded in the confined worker (`crates/pdf-transform/src/optimize_images.rs`). Fewer
pixels are refused by name, because the size at which a picture stands must first be known (`crates/pdf-transform/src/optimize.rs:66`).

## Decision

1. **Held picture, *Smaller…*** opens beside it: *3264 × 2448, shown at 510 dots an inch, 2.8 MB*. One slider from *as it is* to *small*, the result
   shown on the page behind a line one drags, and the new size in figures.
2. **The slider first takes away dots nobody sees**, down to 200 an inch at the largest place the picture stands, then quality. Below that the bar
   says *will look soft in print*.
3. **Pictures that would suffer are left**: masks, line art, pictures already smaller than the result, colour kinds a conversion would change. It says
   which and why.
4. **For the document**: *Reduce the file size…* in the Document heading shows the ten largest pictures with ticks, fonts and leftovers as sums, one
   slider, and the size afterwards *before* anything is written. It writes a clean copy (10842), since an update can only make a file longer.
5. The same walk gives the batch tool its `downsample=`.

**Systems.** None.

**Beneath.** The placed size of every picture: the index of 10810 for one page, a walk for all of them on demand, in the worker, with a bar one can
stop. **Size:** 3 rounds.

**Scope.** None of its own: optimising is in scope today.

**Left to the owner.** The floor of 200 dots.

## Not chosen

*Presets with names* (*web*, *print*, *press*): nobody knows what they do to this file; the figures say it. *Doing it at every save*: loss nobody
asked for.

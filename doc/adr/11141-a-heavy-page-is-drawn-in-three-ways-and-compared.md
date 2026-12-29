# 11141 — A heavy page is drawn in three ways, in turn, and compared

Status: accepted and built. Session 3474. Builds points 1, 4 and part of 7 of ADR 11056 on the command line, and says what they left open.
Clauses: ISO 32000-2 §8.5, §8.6.6, §8.6.7, §8.9.5, §8.11, §9.3.6, §11.6.4.3, §14.11.5.

## Context

ADR 11056 draws the heavy run of a page's paths as a picture, compares, and draws the whole page where the two differ. Session 3468's crude script was wrong on
six pages of 25: it lost a clip, a colour, or brought hidden words to light. Three things were open: where a *run* begins and ends, what lies between a run and the
whole page, and what counts as *the same look*.

## Decision

1. **Heavy** is: the free paths of the page, packed at the file's own level, take 200 kB or more. What is weighed is the content without its paths against the
   content with them, so letters and inline images never make a page heavy. A form that only this page places counts to the page; one that more pages place does not,
   since it would stay in the file.
2. **Three ways, the first that is worth it and looks the same is taken.**
   - *By runs.* A run is a row of paths with nothing else that paints between them, and whole in its `q` and `Q`. The 64 heaviest above 4 kB each become a picture in
     their own place in the painting order. Letters, photographs, shadings and clips stay as they were.
   - *Beneath the letters.* All free paths as one picture in the place of the first. This serves a map with a name after every tenth line, whose runs are too
     short. It changes the order, so only the comparison can allow it. What may not go into a picture stays above it.
   - *Whole.* One picture of the page, its characters over it in text rendering mode 3. A character whose removal changes no dot was seen by nobody and is left
     out; one the file itself shows in mode 3 stays, for it is the words of a scan.
3. **Worth it**: picture and what places it take less than half of what the paths took. A run is a cut-out with an alpha mask only where it does not cover its box,
   and is written in grey or with a palette where its colours allow, without loss, always.
4. **The same look**: drawn at the picture's own resolution before and after, no dot moves by more than 16 of 255 in any colour. One dot is enough to refuse. A
   picture that covers a dot partly is blended once more than its marks were, and each blend rounds, so exact equality would refuse everything.
5. **What is never drawn**: paths in a Separation or DeviceN colour, paths under overprint, and paths in a layer that would leave it. They are *held*: they stay as
   paths over the picture, or stop a way that cannot leave them. A page on which this reader reports something it could not draw stays, and so do one whose instructions
   another page shares and every page of a file whose output intent names a press (§14.11.5): a picture is red, green and blue.
6. **The tags stay.** A run inside marked content is replaced inside it, so the tag keeps its place; paths outside every tag become an artifact in a tagged file.
7. **It is asked for by its own plan.** `Plan::Smaller` carries the plain rewrite and the dots; `Plan::Weigh` writes nothing. A caller of the plain rewrite cannot
   draw a page by mistake.

**Measured**, 26 of the heaviest real pages, each cut out of its file, at 200 dots an inch. 14 were drawn: their painting took 37.9 MB and takes 7.2, and one went from
8.3 MB to 77 kB. `qpdf --check` accepts each, and the words read from each are the same. Six stay because the picture is not under half; three for layers, or for spot
colours and letters used as a clip; one because a page group in CMYK blends differently once its paths are a picture; one because a photograph on it is past our own limit.
The last is not heavy by point 1: half its content is inline images. Two of the 14 come from files made for a press, and in the whole file they would stay by point 5.

## What it costs

- The page is drawn twice at least, and once more for each way that fails.
- A single dot may refuse a page that no person would tell apart. That is the right side to be wrong on.
- The comparison is by this reader's drawing. Another reader smooths edges otherwise, and shows the edge of a run otherwise by a part of a dot.

## Not chosen

- *A count of instructions* as the sign of a heavy page: for 6 of 25 the picture was larger.
- *JPEG for the picture*: lines and flat colours get rings, and the picture packed without loss was already a fiftieth of some pages.
- *A share of dots that may differ*, a thousandth say: a lost road name is less than that.

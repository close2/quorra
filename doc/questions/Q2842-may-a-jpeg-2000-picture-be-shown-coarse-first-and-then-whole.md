# Q2842 — May a JPEG 2000 picture be shown coarse first, and then whole?

Source: round 3343, 2026-12-26, finding 3303-P18; ADR 10297.
Status: **open** — answered when `A2842-may-a-jpeg-2000-picture-be-shown-coarse-first-and-then-whole.md` exists beside this file. No
merge waits for it.

## The situation

A JPEG 2000 picture is slow to decode. One of 1 500 × 1 125 samples takes about 0.8 seconds on one core of this machine, where a JPEG photograph of
twelve times the size takes less. The page waits for it.

The format is built in levels. A quarter of the samples can be decoded alone for 30 % of the work, a sixteenth for 8 %. ISO 32000-2
§7.4.9 names this as something a viewer can use. Most screens show such a picture at a quarter of its samples or fewer.

But the coarse picture is not the fine one made smaller. The format makes its levels with a filter of its own, and this program makes a
picture smaller by taking the mean of each square of samples. On three pictures of the test files the two differ by 5 to 6
levels of 255 on average, by 33 to 42 for one sample in a hundred, and by 115 at the most. Side by side one sees it: the coarse level is a little
harsher. So it cannot simply take the place of the whole decode.

## What can be done

| | a person sees | the cost |
|---|---|---|
| 1 | the picture after a third of the time, a little harsher, and the exact one in its place when the whole decode is done | 30 % more work in all; a picture that changes once while it is looked at |
| 2 | the coarse level only, until somebody zooms in | the page is not what this program shows for the same picture in another format; a zoom waits for a second decode |
| 3 | nothing until the whole decode is done, as today | the wait |

## The ask

1. **Way 1** (recommended), on the screen only. What stands on the page in the end is what stands there today. Print, export, text and
   redaction keep the whole decode. A picture decoded in less than a tenth of a second is not shown twice.
2. **Way 2.**
3. **Way 3, as it is.** Such pictures are rare: 28 of the 1 575 test files hold one, and in 5 of them it has more than a million
   samples.

## What the tree does meanwhile

Way 3. JPEG photographs are not part of this question: ADR 10297 says why a coarse decode gains them little.

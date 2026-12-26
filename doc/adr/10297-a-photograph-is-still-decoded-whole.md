# 10297 — A photograph is still decoded whole: what a coarser decode would give

Session 3343. Status: **accepted** for `DCTDecode`, which is left as it is; `JPXDecode` waits for Q2842. Finding 3303-P18, its first
half; ADR 10294 is the second. Clauses: ISO 32000-2 §7.4.8, §7.4.9, §8.9.5, §10.7.1, §10.7.4. Context: ADRs 0025, 0297, 0321, 1433, 6941.

## The question

A photograph is decoded at its full size whatever size it is shown at. Both codecs can give fewer samples: a JPEG block's
coefficients can be turned into 4 × 4, 2 × 2 or 1 sample in place of 8 × 8, and a JPEG 2000 codestream holds coarser levels.

## Measured

Counted instructions of the decoder alone, one thread, release build.

**`DCTDecode`**, `issue12841_reduced.pdf`'s 5 280 × 3 792 frame, 919 M in all:

| part | share | a coarser decode avoids it |
|---|---|---|
| the entropy decode | 63 % | no: every coefficient's length is in the stream |
| the inverse transform | 11 % | in part |
| the colour conversion | 11 % | in part |
| upsampling, copies, clearing | 15 % | in part |

At half size a quarter of the samples are left, so at most three quarters of 37 % is saved: **28 % at the very best**, and less in
time, since a frame's bands are decoded beside each other already (ADR 1433).

**`JPXDecode`**, `issue5567.pdf`'s 1 500 × 1 125 picture of three components:

| level | instructions | | difference from the mean of the squares, of 255 |
|---|---|---|---|
| whole | 3 210 M | 100 % | |
| 1/2 | 971 M | 30 % | mean 5.0, 99th percentile 33, most 115 |
| 1/4 | 271 M | 8 % | mean 8.0, 99th percentile 51, most 143 |

`issue5549.pdf` and `issue5475.pdf` at 1/2: means 6.0 and 5.7, 99th percentiles 42 and 35, most 89 and 82.

## The decision

**A JPEG photograph is decoded whole.** The gain is a quarter at best and four things stand against it.

1. **The list is read once and drawn at every size.** A coarser decode makes it a function of the size, so a zoom reads the page
   again and decodes again. The whole decode a zoom needs costs more than a turn saved.
2. **It is the same picture only where the reduction is even.** A frame shown at a third of its size is drawn from the mean of 3 × 3
   samples (`Image::area_averaged`). From a frame already halved, those means cannot be had. That mean is itself a departure from
   §10.7.4, which asks for the one sample under each pixel's centre, taken on §10.7.1's word and written down in ADR 0025. A
   picture that also depended on how it was decoded would be a second one.
3. **Our decoder has no such transform.** It would be a patch to the owner's fork of `zune-jpeg`.
4. **A mask, a matte and a colour key are paired with the frame's own samples**, so each needs the whole one.

**A JPEG 2000 picture gains a great deal and does not stay the same picture.** The level is the format's low-pass, not our mean, and no
bound of a few levels holds. §7.4.9's NOTE 3 has it in mind:

> Viewing and printing applications can gain performance benefits by using the resolution progression.

Shown first and replaced by the whole decode, it would change nothing that stays on the page. That is a change a person sees, so it is
asked: Q2842.

## What would open the first half again

A page of photographs whose decode is measured to be most of a turn a person waits for, on frames that no thread can share. The fork
would then take a transform that yields the exact mean of each 2 × 2, 4 × 4 or 8 × 8 samples, and only an even reduction would ask it.

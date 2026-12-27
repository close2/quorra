# 10508 — The samples of a JPEG 2000 image are taken from their own field, and compared with the source's

Status: accepted. Session 3392. Finding 3168-R08. Clauses: ISO 32000-2 §7.4.9, §8.9.5.1 (Table 87), §11.6.5.2.

## Context

A JPEG 2000 image outside the baseline is written again as plain samples. The decoder hands every channel over in the field
of the *widest* one, opacity included. Eight-bit colour beside sixteen-bit opacity came as two bytes a sample and was
written under `/BitsPerComponent 8`: the archived picture was noise. The proof beside it compared the written samples with
the same misread field, so it held.

## Decision

- `laid_out` narrows each channel from the field it came in to its own precision before packing, for colour and opacity
  apart, so the image and its soft mask each state a depth that is their samples'.
- **The proof compares integers with the codestream's own decoded samples**, sample by sample, and not with the bytes the
  rewrite was made from. A proof that reads what the rewrite read cannot find what the rewrite misread.

## Consequences

Four small images, of 8, 8, 4 and 16 bits of colour under 16, 12, 16 and 8 of opacity: before, the archived page differed
from the source by up to 45 of 255; now by nothing.

Test: `deep_jpx::an_opacity_channel_of_another_depth_leaves_colour_and_mask_their_own_samples`.

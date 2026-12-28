# 10508 — The samples of a JPEG 2000 image are taken from their own field, and compared with the source's

Status: accepted. Sessions 3392 and 3422. Findings 3168-R08 and 3421-C10. Clauses: ISO 32000-2 §7.4.9, §8.9.5.1 (Table 87), §8.9.5.2 (Table 88), §11.6.5.2.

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

- **An index is not concerned.** The decoder hands an `Indexed` image's indices over alone, as integers of eight bits
  whatever the codestream's depths, so Table 88's `[0 2^n - 1]` is `[0 255]` for the samples written and no index moves
  beside a deeper opacity channel. The proof is of the integers and not of the `/Decode` pair beside them.

## Consequences

Four small images, of 8, 8, 4 and 16 bits of colour under 16, 12, 16 and 8 of opacity: before, the archived page differed
from the source by up to 45 of 255; now by nothing.

Tests: `deep_jpx::an_opacity_channel_of_another_depth_leaves_colour_and_mask_their_own_samples` and
`::an_index_beside_a_deeper_opacity_channel_stays_the_index_it_is`;
`transcode::tests::a_layout_that_is_not_the_samples_is_not_proved`.

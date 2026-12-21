# 9483 — A JPEG 2000 image stating no colour space keys on its codestream's channels

Status: accepted. Session 3160. Answers half of review 2369's G02. Clauses: ISO 32000-2 §7.4.9,
§8.9.5.1 (Table 87, `/ColorSpace`), §8.9.6.4.

## Context

Table 87 and §7.4.9 let a `JPXDecode` image leave `/ColorSpace` out and take its space from the
codestream. `colour_key_entry` asked `colour_space` for the component count first, which answers
an absent entry with an error, so a colour-key `/Mask` on such an image was refused and the image
drawn unmasked.

## Decision

Where the entry is absent and the codec is `JPXDecode`, the count §8.9.6.4 pairs the key's
ranges with is the codestream's colour channels, read from its headers alone
(`jpx::codestream_colour_channels`, I.5.3.6's channel definitions through
`jpeg2000::Headers::colour_channels`). The domain the ranges are bounded by is
`jpx_sample_domain`'s, as for any JPEG 2000 image; it now takes whether the space is `Indexed`
rather than the space itself. Table 87 counts the dictionary's space and is silent on an image that
states none; reading §7.4.9's codestream space there is this reading, not a quotation.

## Consequences

Test `image_masks::a_colour_key_over_a_jpeg_2000_image_stating_no_colour_space_is_applied`,
failing first. `/Matte` under such a parent (G02's second half) is not changed: `soft_mask_entry`
holds the parent's dictionary and not its stream, so reading its codestream needs the stream
carried there first.

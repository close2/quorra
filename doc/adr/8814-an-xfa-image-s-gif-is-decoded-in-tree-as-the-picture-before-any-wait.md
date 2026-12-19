# 8814 — An XFA image's GIF is decoded in tree, as the picture its stream shows before any wait

Session 3077. Status: **accepted**. Extends ADR 8637 and ADR 8813. Context: the census's second unpainted construction,
"holds an image of type image/gif", four linked documents. Code: `crates/pdf-model/src/xfa/gif.rs`,
`crates/pdf-model/src/xfa/generated/drawing/picture.rs`, `fuzz/fuzz_targets/xfa_gif.rs`.

## What XFA and GIF 89a state

XFA 3.3 page 1234 names "[GIF]" among the formats handled "in all image contexts"; the bibliography's [GIF] is CompuServe's
Graphics Interchange Format, version 89a, of 1990. Its sections 17 to 27 and Appendices E and F, which the module comment
paraphrases by section, are this decoder's definition. GIF's LZW is not PDF's (codes packed from each byte's low bit,
a minimum code size from 2 to 8, no early change), so it is decoded here, not through `pdf_syntax::filter`.

## What the documents hold

Five GIFs across the four documents, every one a single image covering its screen, palette, no interlace; four state a
transparent index (60 by 70 to 2853 by 725 pixels).

## Decision

1. **In tree, as `pdf_model::xfa::gif`**, no new dependency (no GIF crate is in `Cargo.lock`), for ADR 8637's reasons.
2. **Which images are drawn — the multi-frame question.** A page is still and a GIF's stream is a sequence in time:
   section 23 has the decoder wait for an image's non-zero delay, or for the user where its user input flag is set,
   before continuing. The picture decoded is what the stream shows before any wait: the images up to and including the
   first that waits, each disposed of as its graphic control extension says before the next. A single image is itself,
   tiles with no delay between them are all of them, and an animation is its first frame. The rest is not read.
3. **Choices where GIF 89a leaves the display to the decoder**: a pixel no image covers takes the background colour
   (section 18), and is transparent where no global table holds one; a transparent index leaves what is beneath, on a
   page the page (section 23's "not modified"), so it is an opacity of zero and the raster is drawn as `Opacity`;
   disposal 2 restores to the background by the same rule, 3 to what was there before.
4. **The pixel aspect ratio** `(n + 15) / 64`, where stated, scales `actual`'s width; a GIF states no resolution, so
   one sample a point down, ADR 7718's choice.
5. **Budgets**: the screen within the caller's bound before anything is allocated, and the images' pixels summed over
   the stream within the same bound, so many small images over a large screen cannot spend more. Data that ends before
   an image's last pixel, a code past the table, an image outside the screen and a minimum code size Appendix F does not
   admit are each refused by name.

## Consequences

`xfa::gif::tests` (ten) build their streams block by block, one of them Appendix F's code defined by its own step; the
layout test draws a GIF. The fuzz target `xfa_gif` holds that no input panics and a returned picture is four bytes a
pixel of its screen.

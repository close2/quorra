# 10631 — A character identifier past the bound goes with the font, and a space of 33 inks is left

Status: accepted. Session 3417. Finding 3239-M09, its two remaining limits. Clauses: ISO 19005-2 section 6.1.13; ISO 32000-2 §9.7.5, §8.6.6.5.

## A `CMap` that selects an identifier past 65 535

| mitigation | what is lost |
|---|---|
| the font written from the outlines the window draws, its identifiers counted from the first (`program-redrawn`) | the producer's program and its hints |
| the `CMap` without the ranges past the bound | nothing, where no page shows a code of them |
| the page as a picture | the page's content |
| stop | the archive |

The first was built for the rows of a font (ADR 9901) and numbers its glyphs anew already, so the row joins them. It answers in the profiles that
take `program-redrawn`: `as-shown`, `at-least-a-scan`, `no-data-loss`, `state-every-loss`. The second is **not built**. It would keep the program, and it would
convert these files under `refuse-any-loss`, `only-metadata-loss` and `keep-everything`, which stop today.

## A `DeviceN` space of more than 32 colourants

| mitigation | what is lost |
|---|---|
| the marks painted in the space's alternate colours, each tint sent through the tint transform | on a screen nothing. A press loses its inks |
| two spaces of at most 32, painted one over the other | not the same: §8.6.6.5's transform mixes all of them at once |
| the page as a picture | the page's content |
| stop | the archive |

The first is **not built**. The colours of a content stream could be written so; an image or a shading in the space needs every sample converted, and half
of it would answer half of the marks. `at-least-a-scan` and `state-every-loss` take the picture, and the other profiles stop.

Test: `values_past_a_bound::a_character_identifier_past_the_bound_goes_with_the_font_drawn_again`.

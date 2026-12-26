# 10289 — A named character stays named whatever its size

Status: accepted, 2026-12-26. Context: ISO 19005-2 section 6.2.11.7.2; ISO 32000-2 §14.9.4; ADRs 10021, 10061, 10066; found while finding 3290-C05 was
judged on today's code. Amends ADR 10061. Code: `crates/pdf-archive-convert/src/fonts/photographed/text_layer.rs`. Test:
`tests/archive/the_picture_is_always_had.rs`.

## The question

The text under a page's picture is laid glyph by glyph, each in a box. A box without height, or wider than a hundred ems, was not laid, and its
characters were counted among "the codes that name no character". The file names them. At Levels U and A the page then took the loss
`unknown-character`, or was refused under a profile that does not accept it, and the text of a wide box was gone.

Neither shape is rare in principle. Text at size zero is legal, and a replacement (`/ActualText`) is one glyph over all it stands for: over a line of
one-point type it is as wide as the page.

## Decision

- **Text at a size of nothing is unseen text.** It leaves no mark, so it is counted with what lies off the page or is clipped away, and the
  sentence there names the third reason.
- **A wide box is laid.** The bound is now where `f32` stops counting whole numbers, sixteen thousand ems, and a box past it is laid that wide.
  Nothing in either standard bounds a glyph's width there.
- Only a code the file gives no character is counted as one.

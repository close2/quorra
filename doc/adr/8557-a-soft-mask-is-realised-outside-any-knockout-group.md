# 8557 — A soft mask is realised outside any knockout group, whatever names it first

Session 3044. Status: **accepted**. Finding 2475-R04. Context: ISO 32000-2 §11.6.5.1, §11.4.6, §11.7.4.3; `crates/render-raster/src/scene/groups.rs` (`mask_id`).

## What was wrong

`mask_id` walked a soft mask's body with the encoder's `knockouts` and `element_of_knockout` as the first use left them, and cached the realisation for every later use. A mask first named by an element of a §11.4.6 knockout group drew its body as a knockout element: `overprinted` dropped §11.7.4.3's operator and `stroke.rs` withheld §10.7.4's substitutions — and every later use read that.

## Decision

Both counters are saved, zeroed around the body walk, and restored: §11.6.5.1's mask group is rendered on its own onto its own backdrop and has no knockout parent. The `own_space` route already drew a frame through a fresh encoder.

## Tests

`tests/mask_outside_knockout.rs`: a luminosity mask whose body overprints a black stroke keeping red and green over white, used by a mark in the page's lower half, drawn alone and after a knockout group's element names it first. Without the change 384 pixels differed (the stroke's 64 × 6); with it none. A sub-pixel stroke or dot in the body did not discriminate on raster (its analytic coverage equals the substitution's), so the overprint branch is the instrument.

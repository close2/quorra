# 9947 — Circles that touch as written leave one root

Status: accepted, 2026-12-24; built in `pdf_render::blend_parameter` (`shading.rs`) and `sweep_t`
(`raster-gpu`'s `shading.wgsl`). Context: ADRs 9877, 9880; review 3265, finding C02.

## The question

ISO 32000-2 §8.7.4.5.4 gives a point of a radial shading the colour of the last blend circle that passes
through it, which is the greater root `s` of a quadratic. Where the two circles touch from inside, the
coefficient of `s²` is zero, one root has gone to infinity, and the other is the answer.

A file writes such circles in decimals, and `f32` rounds each, so the coefficient arrives as a small
remainder of either sign. Two things then went wrong.

- **The device took the finite root as the difference of two nearly equal numbers.** With circles at 300.1
  and 400.4 of radii 100.3 and 0, a smooth blend became a few flat bands. Its test for a zero coefficient was
  the number `1e-6` besides, so two circles stated in thousandths of a unit counted as touching and painted
  nothing.
- **Where the remainder was above zero, every lane believed the other root.** It lies near two million, on a
  circle of that radius, and `/Extend` lets it be painted: the inside of the circles took the ending colour
  whole. The circles (378.68, 0.06) and (443.22, 64.6) are such a pair. The review did not have this one, and the
  processor drew it wrong as the device did.

## Decision

1. **A coefficient no larger than its own rounding is none.** It is a difference of squares of differences.
   Each difference carries at most half a unit in the last place of the two numbers it was taken of, so the
   bound is `2^-22` times the sum, over the three differences, of each times the two numbers' sizes. In 200 000
   random touching pairs of two decimals the remainder reached half of it. It is relative, so the unit
   a shading is stated in does not matter.
2. **The device takes the stable form of the quadratic**, as `blend_parameter` does already.
3. **Both ask the same question by the same formula**, so a fill, a stroke and the oracle agree.

## Cost

Circles that lie within that bound of touching, and are meant not to touch, are drawn as touching. What
changes is which far circles of the extension reach beyond the tangent line, millions of radii out, and no
colour inside the circles. The bound costs a handful of multiplications for each point asked.

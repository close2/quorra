# 9690 — A curve's chords are counted from its own second derivative

Session 3207. Status: **accepted**, built in `render-cpu::scan::aliased`.
Clause: ISO 32000-2 §10.7.4.

The converter that paints whole pixels says a chord leaves its curve by at most an eighth of a pixel, and counted the
chords from the control polygon's second difference `d` as if the curve's second derivative were `d`. It is at most
`2d` for a quadratic and `6d` for a cubic, and a chord over an `n`th of the parameter is off by at most `|B''| / (8 n²)`.
So the true bound was a quarter of a pixel and three quarters of one. A circle of radius 100 was 28 chords, 0.63 of a
pixel inside the curve at each middle, and 136 pixels it reaches more than a fifth of a pixel into were left out.

**Now** the count carries the factor. The circle is 68 chords and misses none.

**Cost.** Curves take up to √6 times the chords, still at most `MOST_CHORDS` each. `MOST_EDGES` is unchanged, so a path
can reach ADR 6285's refusal with fewer curves. Its witnesses were counted again: `PDFBOX-4778-0.pdf` and
`GHOSTSCRIPT-695040-0.zip-51.pdf` state 61 388 876 edges where they stated 60 933 384, and
`GHOSTSCRIPT-695040-0.zip-37.pdf` 6 974 984 where it stated 6 530 705. Of the 56 first pages of those two issues the
same three are refused and no other.

Test: `render-cpu::scan_conversion_aliased::a_circle_paints_every_pixel_it_reaches_into`.

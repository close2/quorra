# 8375 — Rich text's letter spacing and horizontal scale are set; the census decodes its JPEGs

Session 3021. Status: **accepted**. Context: two census matters. The census binary ran without the
sandbox worker beside it, so every JPEG counted as undecoded and 17 documents were held back by the
harness rather than by the layout. Then "spaces, scales or stretches rich text's glyphs" held back
6 documents; their markup states `letter-spacing` in `em` and `in`, and
`xfa-font-horizontal-scale` from 80% to 110%, and none states a vertical scale or a stretch.

## What the pages state

Page 1202, *Font Scale*: "The xfa-font-horizontal-scale attribute supplies a horizontal scaling
factor", a percentage defaulting to 100%. Page 1204, *Letter Spacing*: the attribute "adjusts the
normal spacing between successive grapheme clusters. This applies within words and also to spaces
between words", its value "a relative measurement" defaulting to 0. Page 57 names the same two as
the container `font`'s `fontHorizontalScale` and `letterSpacing`.

## Decision

1. **The census finds the worker before it reads a document**, where the decoder looks
   (`$PDF_SANDBOX_WORKER`, then `pdf_sandbox::beside::program`), and refuses to run without it: a
   census whose JPEGs fail to decode measures its harness. No decoder is run outside the sandbox.
2. **`template::Font` carries `letter_spacing` (points) and `horizontal_scale`**, so the measure and
   the drawing read one value. A rich text span sets both; an `em` is the span's own size. The host
   multiplies each glyph's advance and outline by the scale and adds the spacing after each
   grapheme cluster.
3. **Choices**: a character the Unicode Standard makes transparent to joining (a nonspacing or
   enclosing mark, a format character) extends the cluster before it and adds no room; the room
   follows every cluster, a run's last too, page 1204 not saying whether a line's last cluster has
   a successor.
4. **Still declined by name**: a vertical scale and a stretch, and a spacing stated as a percentage
   of a space. The template `font` element's own `letterSpacing` and `fontHorizontalScale` are not
   read yet.

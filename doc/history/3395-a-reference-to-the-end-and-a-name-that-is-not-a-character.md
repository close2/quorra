# 3395 — A reference to the end, and a name that is not a character

2026-12-27, `pdf-viewer-audit3395`, `round-3395` at `c77a4cca1`. ADRs [10388](../adr/10388-the-converter-makes-every-reference-name-the-object-that-holds-the-value.md)
to [10390](../adr/10390-the-names-of-a-removed-encoding-go-in-beside-what-was-read.md) corrected, [10514](../adr/10514-a-name-that-selects-a-glyph-is-not-the-files-word-for-a-character.md)
new. Mends `3393-C01` to `C09`, `3365-C02` and `3365-C04`.

- **C01, the window's face.** A font without a descriptor was given the pack's face before the one the window drew. Every order of faces was then held against
  A2746: that route was the only one wrong. Where no shipped face has a glyph for any code the font declares, the window's face is asked all the same.
- **C02, what is read back.** The rewritten source was compared by spelling, so `2.0` beside a link refused the document. It is compared by value.
- **C03, links in use.** A link that the trailer, the encryption dictionary, an object stream or an undecryptable stream still names stays a link.
- **C07, C08.** A chain past the 64 links read is said in the conversion's report. Rebuilt tables, object streams, encryption, rings, links to nothing and
  later generations have tests.
- **C04, the chain of maps.** What a map past the depth of a `/UseCMap` chain says of a code comes before the name of the removed encoding.
- **C05, C09, what a picture leaves out.** The missing text of a simple font is named and is `picture-incomplete`. A font past the 256th is said to be untried.
- **C06, a link's own fault** is placed at the link.
- **3365-C02, 3365-C04.** A `TrueType` font written as `Type1`, and a face embedded for a font without an encoding, have a `/ToUnicode` where the names that
  select their glyphs would read as characters the file does not state.

**Found by running the tests.** A file whose links are named only by its encryption dictionary or its object streams was refused, because there was nothing to write
again. On a machine without fonts of its own, the program of the shipped face went on saying the character that the name had said.

**Gates.** None was run here: the draft was compiled, linted and tested by name through the shared slot. The build round runs them.
On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.

# 7826 — A DCT-coded image mask is refused by name

Session 2952, an audit round (review 2369, finding G01). Status: **accepted and built**
(`stencil_of_eight_bit_samples` in `crates/pdf-model/src/image/dispatch.rs`, asked by
`inconsistent_entries` and by `mask.rs`'s `explicit_entry`; the tests in
`crates/pdf-model/tests/dct_stencil.rs`).

## The question

A `DCTDecode` image with `/ImageMask true` was painted as an opaque grey picture: the conversion
applied `/Decode` to the grey channels and kept the decoder's alpha, so the fill colour a stencil
paints was never read, and the same stream as an explicit `/Mask` masked nothing.

## The reading

ISO 32000-2 §8.9.6.2: an image mask "is a monochrome image in which each sample is specified by a
single bit". Table 87: "a RunLengthDecode or DCTDecode filter shall always deliver 8-bit samples".
The two entries are inconsistent with each other, and §8.9.5.1 says what that is: "Attempting to
use an image dictionary whose entries are inconsistent with each other or with the current colour
space shall cause an error." `JPXDecode` is not the same case: §7.4.9 states its stencil, "a single
colour channel with 1-bit samples".

## The decision

Refused by name where the image is drawn, the report quoting Table 87's sentence, and reported
unusable where the stream is named as an explicit `/Mask`. Thresholding the grey frame was
considered and not taken: the standard answers the file with an error, and a threshold would be a
reading of this program's invention.

**Left as a question:** the same sentence names `RunLengthDecode`, whose output is bytes whatever
the image; a run-length-coded mask is read as one-bit samples packed eight to the byte, as every
other byte filter's output is. Whether Table 87 means its sentence of that filter's samples or of
its bytes is not decided here.

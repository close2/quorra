# 8813 — An XFA image's TIFF is decoded in tree, through the filters a PDF stream goes through

Session 3077. Status: **accepted**. Extends ADR 8637 (an XFA image's BMP) and ADR 7718 (its JPEG and PNG). Context: the
XFA page-one census's top unpainted construction was "holds an image of type image/tif", five linked documents and one
of the corpus, with `image/tiff` two more. Code: `crates/pdf-model/src/xfa/tiff.rs`,
`crates/pdf-model/src/xfa/generated/drawing/picture.rs`, `fuzz/fuzz_targets/xfa_tiff.rs`.

## What XFA asks

XFA 3.3 page 1502: "The set of image formats supported by an XFA processor is application dependent". Page 1234 names
what its producer's products handle "in all image contexts", "[JPEG], [PNG], [TIFF], [GIF] and [BMP]", and the
bibliography's [TIFF] is "TIFF™ Revision 6.0 Final — June 3, 1992. Adobe Systems, Inc., 1992." That revision is this
decoder's definition; the module comment states each structure and field it reads, by section.

## What the documents hold

Three distinct TIFFs across the eight documents. Six documents share one 113 by 150 logo (2461 bytes): little-endian,
uncompressed, one bit a sample, `BlackIsZero`, one strip, 118.11 samples a centimetre. `xfa_fish_licence` holds an 891
by 212 uncompressed bilevel image under `WhiteIsZero` at 300 an inch. `xfa_bug1718670_1` holds two eight-bit greyscale
images compressed by LZW with `Predictor` 2, one in six strips.

## Decision

1. **In tree, in `pdf-model`, as `pdf_model::xfa::tiff`**, and no new dependency (no TIFF crate is in `Cargo.lock`):
   what is read is a header, one directory and rows of bytes, under `#![forbid(unsafe_code)]`, beside ADR 8637's BMP and
   for its reasons. It is public so that its fuzz target reaches it.
2. **LZW and Deflate strips go through `pdf_syntax::filter`**, the decoders every `LZWDecode` and `FlateDecode` stream
   goes through, and `Predictor` 2 through `filter::apply_predictor`: ISO 32000-2 §7.4.4 states the same two codes, TIFF's
   LZW being the code with `/EarlyChange` 1 and its horizontal differencing §7.4.4.4's TIFF predictor. One decoder for
   one algorithm, bounded once. PackBits (section 9) is a dozen lines of its own.
3. **Built**: the first image of either byte order, in strips, bilevel or greyscale at 1, 2, 4 and 8 bits, RGB at 8,
   palette at 1, 2, 4 and 8; uncompressed, LZW, Deflate (8, and the 32946 written before the code was assigned),
   PackBits. **Declined by name**: the CCITT compressions and JPEG, every other photometric interpretation (CMYK, YCbCr,
   CIELab, the mask), other depths, tiles, `PlanarConfiguration` 2, `FillOrder` 2, extra samples (alpha among them),
   a `SampleFormat` other than unsigned integers, and a strip that stops before its end-of-information code — refused
   whole rather than drawn as far as it goes. A `RowsPerStrip` of 0 and a `ColorMap` value past 65535 are refused, never
   clamped. The CCITT codes have a decoder in the tree (`pdf-ccitt`); no document
   needs them, and taking them is its own slice.
4. **A multi-page TIFF is read for its first image**, section 2's "first IFD": an XFA image is one picture and no XFA
   construction names a page of a TIFF.
5. **Budgets**: the caller's bound of pixels (`1 << 28`, a PDF image's) checked from the directory before a strip is
   read; each strip's decoder held to the bytes `RowsPerStrip` rows need, so a small strip cannot inflate past them.
6. **Resolution**: `XResolution` and `YResolution` in `ResolutionUnit` 2 (inches) or 3 (centimetres) give `actual`'s
   size; unit 1 or none, the 72 samples an inch ADR 7718 chose.
7. **A TIFF is recognised by `II*\0` or `MM\0*`**, after the JPEG, PNG and BMP signatures, page 751 letting the data
   override the `contentType`.

## Consequences

Tests build their files field by field from the revision (`xfa::tiff::tests`, fourteen) and through the layout
(`a_tiff_and_a_gif_are_drawn_through_the_layout`). The fuzz target `xfa_tiff` holds the claim that no input panics and a
returned image is four bytes a pixel within the bound.

# 8637 — An XFA image's BMP is decoded in-tree, the variants the documents hold

Session 3055. Status: **accepted**. Extends ADR 7718 (an XFA `image`'s JPEG and PNG). Context:
the XFA page-one census's top held construction was "holds an image of type image/bmp, which this
program does not decode": eleven linked documents and two of the corpus, every one an embedded
picture of a Designer template. Code: `crates/pdf-model/src/xfa/bmp.rs`,
`crates/pdf-model/src/xfa/generated/drawing/picture.rs`, `fuzz/fuzz_targets/xfa_bmp.rs`.

## What XFA asks

XFA 3.3 leaves the formats to the processor: "The set of image formats supported by an XFA
processor is application dependent" (page 1502), and names what its producer's products handle "in
all image contexts", "[JPEG], [PNG], [TIFF], [GIF] and [BMP]" (page 1234). Its only worked example
of image data is a BMP (page 147, Example 4.27, "a raster scan of a black circle within a square
black frame"). The bibliography defines the format by reference: "Microsoft has never released a
specification for the Windows BMP format", the information being in "BITMAPFILEHEADER,
BITMAPINFOHEADER, BITMAPV4HEADER and BITMAPV5HEADER". Those structures, as Microsoft documents them
in `wingdi.h`, are this decoder's definition; the module comment states each field it reads.

## What the documents hold

Ten distinct bitmaps across the thirteen documents (the same Designer logos recur): every one a
40-byte `BITMAPINFOHEADER`, `BI_RGB`, a positive height (the bottom row first); nine at 24 bits a
pixel, one at 1 bit with a two-entry table (`imm1295e`'s family, 1147 by 279 at 300 samples an
inch). Resolutions: 3780 pixels a metre (96 an inch) on five, 11811 (300) on one, none stated on
four. Six state `bfOffBits` 0 (ADR 8638).

## Decision

1. **In-tree, in `pdf-model`, as `pdf_model::xfa::bmp`**, and no new dependency: what is read is a
   fixed header and rows of bytes, about two hundred lines under `#![forbid(unsafe_code)]`, smaller
   to read than any crate's surface; `image`'s codec would bring that crate's whole graph into the
   document process for one format. It is public so that the fuzz target reaches it, as
   `xfa_barcode`'s encoders are.
2. **Built: `BITMAPINFOHEADER`, uncompressed, 1, 4, 8 and 24 bits a pixel, either row order.** The
   documents need 1 and 24; 4 and 8 are the same indexed path at another width, and the row order
   is one sign. **Declined by name**: `BITMAPCOREHEADER`, `BITMAPV4HEADER` and `BITMAPV5HEADER`
   (the latter two carry a colour space this decoder would have to read), every compression
   (`BI_RLE8`, `BI_RLE4`, `BI_BITFIELDS`, `BI_JPEG`, `BI_PNG`, the CMYK ones) and 16 and 32 bits a
   pixel. A pixel index past a shorter table is refused rather than guessed.
3. **Budgets**: the caller's bound of pixels (the bound a PDF image is held to, `1 << 28`), checked
   from the header before anything is allocated, and the rows checked to lie inside the data
   before the output is reserved, so a small file cannot claim a large allocation.
4. **Resolution**: `biXPelsPerMeter` and `biYPelsPerMeter` give `actual`'s size where both are
   positive; otherwise the module's 72 samples an inch, the choice ADR 7718 made for JPEG and PNG.
5. **A BMP is recognised by its `BM`**, after JPEG's and PNG's signatures, page 751 letting the data
   override the `contentType`.

## Consequences

Tests read their expectations from the structures and from Example 4.27 (`xfa::bmp::tests`,
`a_bmp_is_drawn_and_an_offset_of_zero_is_a_repair_said`). The fuzz target `xfa_bmp` holds the
claim that no input panics and a returned bitmap is four bytes a pixel. TIFF and GIF stay declined
by their content types.

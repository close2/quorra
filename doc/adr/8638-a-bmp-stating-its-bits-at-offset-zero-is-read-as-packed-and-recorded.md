# 8638 — A BMP stating its bits at offset 0 is read as a packed bitmap, and the repair recorded

Session 3055. Status: **accepted**. Context: ADR 8637's census found six of ten bitmaps in XFA
templates whose `BITMAPFILEHEADER` states `bfOffBits` 0. Code: `crates/pdf-model/src/xfa/bmp.rs`
(`Bitmap::offset_unstated`), `crates/pdf-model/src/repair.rs` (`XFA_BMP_OFFSET_ZERO`),
`crates/pdf-model/src/xfa/generated.rs` (`Converted::repaired`, `Generated::repaired`, `page_one`).

## Why it is a repair

`bfOffBits` is the offset from the start of the file to the bitmap's bits. Zero places them on the
file header's own `BM`, which no bitmap can mean, so the value the file states is unusable, and
reading the bits anywhere is a reading the file did not state. Declining would leave eleven
documents' logos unpainted and every one of those pages on the producer's appearance.

## Where they are read

Each of the six files is fourteen bytes of file header, the 40-byte information header, its colour
table and its padded rows — `301 × 114` at 24 bits is `54 + 904 × 114 = 103110` bytes, its length;
five are exactly that long and one a byte longer — which is the layout of a packed bitmap: Microsoft's `BITMAPINFO` (the header and the
table) followed by the bits, the form a bitmap takes where no file header carries an offset. So
the bits are read after the colour table. A stated offset inside the headers or the table other
than 0 is refused: it names a place, and that place is wrong.

## How it is said

The decoder answers `offset_unstated`; the XFA image path carries the class
`model/xfa-bmp-offset-zero` out of the conversion (`Converted::repaired`, once a class a page), and
`page_one` records it on the document's repair log. The site is the whole file: the image's data
may be the template's or the data's, and the conversion keeps neither stream. The page is still
generated: a repair recorded is said, as every other class on the log is, and is not a
construction the page failed to draw.

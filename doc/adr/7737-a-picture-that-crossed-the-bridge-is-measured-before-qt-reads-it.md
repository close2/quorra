# 7737 — A picture that crossed the bridge is measured before Qt reads it

Session 2941. Status: **accepted**. Answers 2364-D09. Context: `CLAUDE.md` principle 3,
`pdf_render::Image::is_consistent`, `viewer-gtk`'s `PixelError` (the checked path in the other host).

## The finding

`window.cpp` built a `QImage` from an attachment preview's or a thumbnail's width and height, with no
check that the buffer holds `width * height * 4` bytes. Those dimensions come from a document
(§12.3.4, §12.3.6), and `pdf_render::Image`'s fields are public. A short buffer would have been read
past its end in unconfined C++. The frame and print paths did check the length, but in `qsizetype`,
and cast the width to `int` unchecked.

## Decision

Two checks, one on each side of the bridge:

- **Rust**: `qt_page` sends an image that fails `is_consistent` as a row with no picture, keeping its
  label. `a_miniature_shorter_than_its_dimensions_crosses_as_none` holds it.
- **C++**: `rgbaFits` is asked before every `QImage` that borrows bridged pixels: the preview, the
  thumbnail, the printed page and the frame. Both dimensions must be non-zero and fit `int` with
  their four-byte stride, which also bounds the product, and the buffer must hold at least that
  many bytes. A mismatch is refused by name on the terminal ("refused: a page's thumbnail of 2x2
  samples arrived in 4 bytes …"). An empty picture is a page that states none, and passes quietly.

The C++ check is not exercised by a test: `viewer-qt` has no C++ test harness, and its Rust half
cannot hand C++ a buffer the Rust check has not already refused. The check is the reader's own
guard, kept on the side that reads.

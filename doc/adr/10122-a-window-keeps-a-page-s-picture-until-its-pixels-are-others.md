# 10122 — A window keeps a page's picture until its pixels are others

Status: accepted. Session 3305. Builds 3303-P02 and 3303-P14 of [review 3303](../reviews/3303-performance-evaluated.md).
Code: `crates/viewer-core/src/page_pixels.rs` (`PagePixels`, `PixelSerial`); `Textures` in
`crates/viewer-gtk/src/page.rs`; `QtFrameSink` in `crates/viewer-qt/cpp/window.cpp`; `owe_the_repaint` in
`crates/viewer-ffi/src/window/repainted.rs`.

## What was counted

Two pages of `doc/PDF20_AN001-BPC.pdf` in a window on a virtual display, at rest, and a pointer moved over them.
`--trace=frames` prints what each refresh copied.

| a pointer move | before | after |
|---|---|---|
| `quorra-gtk`, two pages of 609 × 862 | 4 199 664 bytes | 0 |
| `quorra-qt`, two pages of 616 × 872 | 4 297 216 bytes | 0 |

The window of the C interface copied nothing here, because it tells its caller which pictures are new (ADR 2168). It
read every byte of them at each drain to find out. It reads none now while the pixels stand.

## Decision

**The pixels state a serial.** `PagePixels` is a raster and a number no other pixels of the process were given.
`viewer_core::FrameView` carries one, and so does every picture `viewer-host` puts in a frame's place: a page part
drawn, a retained page, an oversized page's window, and the look taken while page one is read. A window keeps its
picture under the serial and makes another when the serial is another.

**No way to write the pixels leaves the serial standing.** The type has no `DerefMut`. `rows_mut`, the one way to the
bytes, takes a new serial first. A cause of change that somebody adds later cannot be forgotten, because it does not
have to be named.

**A picture is kept for as long as it is shown.** What a refresh did not show is let go at its end, so a window holds
no more pixels than it did.

## What was not chosen

- **An event that says the page changed.** Every cause of a change would have to raise it, and the one that did not
  would leave a wrong page on the screen.
- **A comparison of the pixels.** It reads all of them to learn that nothing moved. The C interface's window keeps its
  digest behind the serial, because a page drawn again is most often the same page, and there the digest spares its
  caller a copy and an upload.
- **The address of the bytes.** The next frame of the same size is often given the same one.
- **A premultiplied image in Qt**, the review's second half. `QImage::Format_RGBA8888` is converted at each paint, and
  converting once gives the same picture to the byte. An opaque page at its own size painted in 2.21 ms unconverted and
  2.19 ms converted, so nothing is gained where a page rests. A stand-in that is scaled went from 9.20 to 6.49 ms, and
  the conversion costs 4.87 ms against the copy's 3.92 ms for 18 MB. A stand-in is shown for a frame or two.

## What it costs

- One type more between the viewer and a window, and a lookup by serial in three windows.
- Pixels drawn again to the same bytes are a new serial, and one copy that was not needed.
- A selection, a caret, the focus and the theme are shapes and colours over the page. They copy nothing, and they
  have to stay that way: a window that drew one into the page's own picture would show it until the page changed.

## What still copies

A poster, a clip's picture and its controller bar are made anew at each refresh and have no serial. They are on the
screen only where a page has media.

## The other hosts

The C# host copies the pictures `quorra_owed_repaint_fresh` calls new and needed no change. A caller of the plain
session copies with `quorra_frame_copy` when it chooses to; the interface gives it no serial.

## What holds it

`every_kind_of_change_reaches_a_caller_that_copies_only_what_is_new` (`viewer-ffi`) and
`every_kind_of_change_reaches_a_window_that_keeps_its_images` (`viewer-qt`) turn an edit, an undo, a layer, a note, a
page, a zoom, a layout, a resize and another file under the same page number, and compare every kept picture with the
page. They turn the pointer, the selection, the find bar and the focus too, and nothing may be copied there.
`a_texture_is_kept_until_its_pixels_change` (`viewer-gtk`) holds the texture's half. With a serial that never moves all
three fail.

# 11743 — A window's picture is drawn through a format that does not encode

Status: accepted and built. Session 3565. Clauses: ISO 32000-2 §10.3 (what a frame holds is already the screen's colour). Code: `raster/crates/raster-gpu/src/surface.rs`.
Closes 2338-V01 of the audit.

## Context

A frame holds the bytes the screen is to show. Where a screen offered no `Bgra8Unorm`, the first format of its list was taken, and that may be an sRGB one: the device then takes what is
drawn for linear light and encodes it, so a grey of 128 is shown as 188 and the page looks washed out.

## Decision

1. An eight-bit format that stores what it is given is taken first, blue first or red first, then the ten-bit one.
2. A screen with sRGB formats alone keeps its swapchain in one of them, and every pass draws through a **view** in the same layout without the encoding. The screen gets the same bytes.
3. An adapter that cannot make such a view (OpenGL, Vulkan on Android), and a screen with formats of other kinds alone, is refused by name with what it offers. The window then draws on the
   processor, as with no device at all.

The pipelines are compiled for the format drawn through, and the warm-up asks the same question.

## Not chosen

- *Taking the encoding back in the last shader*: a mark is blended by the device into the picture itself, which an encoding format does in linear light. The values of §11.3.6 would be others.

## How it is held

The choice is a function of a list, tested over lists. That the view stores bytes as they are is tested with a texture in the place of the window's, so no such screen is needed.

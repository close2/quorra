# 10254 — An image placement's binding is kept between frames

Session 3336. Status: **accepted, built**. Builds what ADR 8802 decided. Finding 3303-P17. Context: raster ADRs
0011, 0020, 0035, 0040; ADRs 1493, 7885.
Code: `raster/crates/raster-gpu/src/device/kept_images.rs`, `device/rare.rs` (`image_bind`), `device/resident.rs`
(`release`). Tests: `raster-gpu`'s `kept_image_placements` and `device_objects_per_frame`.

## The measurement

`device_objects_per_frame`, software Vulkan, the archetype pages at 1191 × 1684, a frame drawn again:

| page | buffers | bind groups | textures |
|---|---|---|---|
| median, before and after | 4 | 2 | 1 |
| image page (32 placements), before | 36 | 34 | 1 |
| image page, after | 4 | 2 | 1 |
| layered (16 groups, a soft mask), before and after | 38 | 36 | 5 |

Over 300 repeated frames of the image page the host's time inside the create calls fell from 3.57 ms to 0.57 at the
least and from 6.67 ms to 0.91 at the median, on a loaded machine and a test build. **The card's figure is
owed**: it was hung for the whole round. ADR 8802's 9.8 to 13.9 ms a frame was the card's.

## The decision

1. **A placement under no soft mask and no residue clip keeps its uniform and bind group.** Everything else it is
   bound to is the device's for its life, so the binding is a function of two things: the texture's view and the
   uniform's 160 bytes.
2. **Those two things are the key, whole.** The view is compared as the object it is and held by the key, so no later
   view can be taken for it. The bytes carry the placement, the clip, the alpha, the filter and the attachment's size
   and origin. There is nothing to invalidate: a change of any of them is another key. A kept uniform is never
   written again. The texels may be filled further under a kept binding (ADR 1493), and the draw reads them as they are.
3. **A placement that reads no scratch is bound to the dummy.** It was bound to the frame's scratch, which it never
   sampled, and which would have made every binding on a page with one residue clip that frame's own.
4. **256 are kept.** A page may place one image any number of times and no budget is charged for these. Past the bound
   the ones the present frame has not drawn go first, once a frame; the rest of a larger page is made each frame.
5. **An image's release drops its bindings**, because a binding holds its texture's memory. A device made after a loss
   starts with none, since the store is a field of the device.

## What was measured and left

- **The group's composite** (a buffer and a bind group each). It binds textures that are the frame's own, so keeping
  the binding would keep the textures; ADR 8802 put its share at 3 to 4 % on the card.
- **The group's texture.** raster ADR 0040 measured a texture's creation at 0.06 ms the first time and under 0.01 after.
- **The four buffers and two bind groups every page makes.** About half a millisecond of software Vulkan's frame, and
  the instance buffers among them are sized by the page.

## What holds it

The census test holds the image page's repeated frame to the median page's count. `kept_image_placements` draws eleven
placements that each differ in one thing, four images in one place with the one before released, and pages past the
bound, each on a device that drew all the others and on a new one, and asks for the same bytes; it also reads the
driver's allocation before and after a release. Three wrong caches were tried on it: one that ignored the bytes, one
that ignored the view and one that kept a released image's bindings. Each failed.

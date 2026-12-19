# 8802 — A frame's device objects are counted, and the image page earns a cache

Session 3075. Status: **accepted; the instrument is built** (`raster-gpu`'s `device_objects`, every
`create_buffer`, `create_bind_group` and `create_texture` of the crate through it; the test
`device_objects_per_frame`), **the cache is not built yet**. Audit 2327 finding H07; ADRs 0040, 7885.

## The instrument

A thread-local census (ADR 7885: tests run on threads of one process, so a process-wide count would
take another test's frames for this one's) of buffers, bind groups and textures created, and the
host time spent inside the three create calls — about 40 ns of counting against microseconds of
driver. It is not a field of `Counters`, because `retained_replay` and `encode_threads` compare
`Counters` for equality across frames and a time would break that; the reader around a frame gets
the same figures. The test draws each scene three times and holds the second and third frames to
the same counts.

## The count

`raster-pages`' median page and image page and a layered scene (sixteen groups, multiply blends, a
soft mask), 1191 × 1684, read back; the RX 580 under radv, on a loaded machine:

| scene | buffers | bind groups | textures (first / repeat) | create time, repeat frame | share of frame |
|---|---|---|---|---|---|
| median page | 4 | 2 | 3 / 1 | 0.9–2.9 ms | 3–5 % |
| image page | 36 | 34 | 2 / 1 | 9.8–13.9 ms | 13–14 % |
| layered | 38 | 36 | 5 / 5 | 6.3–7.9 ms | 3–4 % |

llvmpipe gives the same counts and 11 % for the image page's repeat frame. Neither scene reached
the compute or winding lanes, so their buffers are not in these counts.

## The decision

The image page's per-image and per-pass uniform buffers and bind groups are a visible share of a
repeat frame on both devices, so a cache earns its keep there and nowhere else counted. The first
candidate is the per-image uniform buffer and its bind group, kept across frames for an image whose
parameters have not changed; the test above is its measure. It was not built here: building it is
its own change, gated by this count falling.

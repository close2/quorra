# 7069 — A bare JPEG 2000 codestream of five and more components is decoded under a header that states no colour

Session 2858. Status: **accepted**. Context: ADR 7053 §3 (what it left), the owner's
`doc/questions/A2308` and `A2246`, ADR 6165. ISO 32000-2 §7.4.9, Table 87 (§8.9.5.1); ISO/IEC
15444-1 A.5.1, I.5.1–I.5.3.2. Code: `pdf-sandbox`'s `jpx_bare_codestream_of_many_components`, called
by `jpx_under`. Tests: `five_channels_under_a_declared_device_n_space_are_all_colour` (`pdf-model`,
`images_suite`), `a_deep_five_component_raw_codestream_is_written_back_raw` (`pdf-transform`).

## 1. The problem

`hayro-jpeg2000`'s bare-codestream parser behaves as though a colour specification box said grey
(fewer than three components) or sRGB (three or more), then repairs that guess to the channel count
for one to four components and refuses anything past four as "too many channels". So neither the
viewer nor a redaction could read a bare codestream of five or more components, and ADR 7053's
writer half was unreachable for five components.

## 2. The decision: a wrapper, not a patch

Where the data starts `SOC`, `SIZ` and `Csiz` is five or more, `pdf-sandbox` decodes it inside a
JP2 signature box, a file type box and a header box holding I.5.3.1's image header (`NC` = `Csiz`,
`C` 7, `UnkC` 1, `BPC` from `Ssiz` or 255 with I.5.3.2's bits-per-component box), and **no** colour
specification box. The pinned decoder reads a missing colour box as unknown and counts the channels
from the codestream: `ColorSpace::Unknown { num_channels }`, no opacity. What leaves the worker is
`Colour::Unknown` and the count, and `pdf-model` sets that count against the dictionary's
`/ColorSpace`, which §7.4.9 says "shall determine how the image samples are interpreted". The
wrapped bytes never leave the worker. I.5.3 requires a colour box in a JP2 file, so the wrapped form
is not a file anyone may write; here it only tells the decoder the channel count.

A patch to `close2/hayro` would have touched the owner's fork (A2246) for a behaviour the public
API already offers. No patch was written and no Q was filed.

## 3. What is not changed

One to four components still go through the decoder's own guess. Two (grey plus a supposed opacity
channel) is what `pdf-model`'s §7.4.9 reading already resolves against `/SMaskInData` and
`/ColorSpace` (`read_the_supposed_opacity_channel`), and ADR 7053 built that case end to end, so
moving it to the wrapper would change the opacity reading of every two-channel bare codestream in
order to fix nothing.

## 4. Cost

One allocation the size of the codestream plus about 60 bytes, only for the five-and-more case.
Every codestream with fewer components is read as before.

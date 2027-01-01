# 11618 — A transfer function is written into the colours it decides

Status: accepted. Session 3548. Finding 3239-M17. Clauses: ISO 19005-2 and ISO 19005-4 section 6.2.5; ISO 32000-2 §10.5, Table 57, §8.9.5.2, §8.6.6.3, §11.7.5.2.

§10.5 maps each colour component by the function before it reaches the device. Where a mark is opaque and its colour is
stated in a device space the screen is sent as it is, the function of the colour is a colour, and the page can say that one.

| mitigation | what is lost |
|---|---|
| the function's result set after each colour it applies to, the images given it as a table or a `/Decode` | nothing on a screen. A press is sent the colour a screen shows |
| the function removed, the function itself kept as a file (`keep = "attach"`, 4f and 4e) or in the history | what the page looked like |
| the page as a picture | its text and lines |
| stop | the archive |

**Built, asked of nobody** (`carried_transfer`), for the whole file or not at all. The producer's operators stay as they stand, and
after each that selects a `DeviceGray` or `DeviceRGB` colour the operator that selects the result follows; likewise after
each `gs` that changes the function. An image in `DeviceGray`, or `Indexed` over a device space, keeps its samples and
gets a table of the results. One in `DeviceRGB` gets a `/Decode` where each function is a straight line.
The functions are written whole in the report and the file's history.

**What is the same.** Every point a mark covers. A pixel the edge of a mark crosses is no part of the PDF's model: this viewer mixes
mark and ground there and applies the function to the mixture, where the archive mixes the finished colours. Under a steep
function, an inversion, such an edge pixel differs; no clause says which is right.

**Left to the other answers**, because the same picture could not be proved: `DeviceCMYK` and every space that is
no device space, patterns, shadings, inline images, an image in `DeviceRGB` under a curve, a colour a form or a Type 3
glyph takes from whoever draws it, anything transparent (§11.7.5.2 applies the function after the blend), a page
with a `DefaultGray` or `DefaultRGB`, a halftone's own function, and an entry that is none of Table 57's forms.

**Profiles.** None changes. Each that stopped or took a picture does so now only for what is left, `refuse-any-loss` among them.

Tests: `carried_transfer_functions`: the page before and after, drawn by this reader with each edge on a pixel's, is the same within one step of 256.

# 8453 — An inline image's LZW data is written as Flate inside its `BI` … `EI`, the samples unchanged

Session 3031. Status: **accepted, built**. Amends ADR 0816's fence for one half of
`file-structure/inline-image-filters` (`doc/todo/72` section 2). Context: ADRs 0816, 3373, 3533,
8302; `doc/questions/A50`, `doc/questions/A978`, `doc/questions/A1176`. Clauses: ISO 32000-2 §7.3.8,
§7.4.4, §8.9.7 (Tables 91 and 92); ISO 19005-2 section 6.1.10; ISO 19005-4 section 6.1.9.
**Amended by ADR 9855**: the rewrite is made before a page is photographed, and composes with the other content repairs.

## The question

Both parts forbid an inline image's `/F` to name `LZWDecode` (or `LZW`), `Crypt`, or a name outside
the base standard's list. Meeting the row means rewriting bytes between a `BI` and its `EI`, inside
the producer's content stream, which ADR 0816's fence stops unless an argument shows no mark moves.
The veraPDF corpus holds seven documents at this site; four state LZW under one of its spellings
(`/LZW`, `/LZWDecode`, `[/LZW]`), and the rest a name no table lists (`/Lzw`) or `Crypt`.

## The argument

§8.9.7 says what the bytes after `ID` are:

> The bytes between the ID operator and a white-space token, but before the EI operator shall be treated the same as a stream object's data ( see 7.3.8, "Stream objects"), even though they do not follow the standard stream syntax.

So an inline image's data is a stream's data, and §7.4's filters are its encoding, not its marks:
the samples §8.9.5 paints are the bytes the chain decodes to. `Rewrite::FlateInsteadOfLzw` already
rests on this for a stream object, and §8.9.7 admits the replacement for an inline image by name
("The image data in an inline image may be encoded by using any of the standard PDF filters except
JPXDecode, Crypt and JBIG2Decode"; Table 92 abbreviates `FlateDecode` as `Fl`). Re-encoding the
decoded bytes as Flate therefore changes the file's statement about how the samples are stored and
nothing a reader paints: the authoring line's test (CLAUDE.md, *does the operation invent marks?*)
answers no, as it did for A50's operator spelling, A978's `/I` and ADRs 1176, 3533 and 8302.

`Crypt` is not the same case: decoding it means a key, and §8.9.7 forbids it outright, so what the
data says is not known from the file alone. A name no table lists states no decoding at all. Both
stay fenced by name, answered only where a photograph takes the page (A1176).

## The exception, closed

Inside one `BI` … `EI`, and nowhere else, exactly these may change:

1. the value of `/F` (or `/Filter`): the stages in front of the first image codec become one
   `FlateDecode`, and an image codec after them is kept, each spelled in full as Table 6 lists it;
2. the value of `/DP` (or `/DecodeParms`), fitted to that chain as `with_flate` fits a stream's
   (a `null` for the Flate stage, the codec's own entry kept), the entry removed where no stage keeps
   parameters — the predictor and `/EarlyChange` are spent by the decode;
3. the value of `/L` (or `/Length`), where the dictionary states one, to the new data's length;
4. the bytes from the end of `ID` to the start of `EI`, written as one space, the Flate data and
   one newline.

Never: another key of the dictionary or its spelling, the `BI`, `ID` or `EI` tokens, any byte
before `BI` or after `EI`, an image whose dictionary or data this reader had to repair or read
past (`inline_image::scan`'s `repairs`, `set_aside`, `unread_data`), a chain whose LZW stage sits
behind an image codec, a chain that also names `Crypt` or an unlisted name, and a data that, written,
would hold `EI` between white-space — a reader that finds the end by searching, which §8.9.7 leaves
open before PDF 2.0's `/L`, would end the image there. Each image is proved by reading the written
stream back through `inline_image::scan` and comparing its decoded bytes with the source's.

A stream another content repair writes is refused rather than written twice, as ADR 3373's is.
Under `as-if-printed` the photograph still answers the row first, as for `/I`.

## Consequences

`Rewrite::InlineFlateInsteadOfLzw`, `Mechanical`: nothing is lost, so no profile asks for it. The
row's shape `LZWDecode` is answered; `Crypt` keeps the fence's sentence. Measured: the record,
`doc/history/3031-*`.

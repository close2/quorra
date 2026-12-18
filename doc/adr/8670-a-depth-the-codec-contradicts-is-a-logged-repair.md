# 8670 — A `/BitsPerComponent` that contradicts its codec's depth is read at the codec's depth and logged

Session 3059. Status: **accepted**. Finding 2369-G04. Context: ISO 32000-2 §8.9.5.1 Table 87; ADR 3477 (every default is a
logged repair); ADR 3691 (`model/image-depth-absent`); ADR 1242 (a JPEG 2000 key's domain is the codestream's).

Table 87 asks `/BitsPerComponent` to "be consistent with the size of the data samples that the filter delivers" and fixes that size
for three codecs: "A CCITTFaxDecode or JBIG2Decode filter shall always deliver 1-bit samples, a RunLengthDecode or DCTDecode filter
shall always deliver 8-bit samples". The `DCTDecode`, `CCITTFaxDecode` and `JBIG2Decode` routes already decode at the codec's depth
and never read the entry, so a contradicting entry was absorbed without a word, while `colour_key_entry` read the same entry and
refused a `DCTDecode` image's valid 8-bit key as outside a stated 4 bits' range.

**Decision** (the finding's smaller change): the samples are what the codec delivers, so every route reads the codec's depth —
`mask::codec_depth` — the colour key included, and a stated value that disagrees is logged as the new class
`model/image-depth-contradicts-codec` (`samples_of`, before the codec arms; an image mask's depth stays refused by
`inconsistent_entries`). An absent entry behind those codecs is not logged: the codec states the depth. `pdf-archive` maps the class
to section 5.1 (`base`), as `image-depth-absent` is.

**Test.** `image::tests::a_depth_the_codec_contradicts_is_recorded`: a CCITT image stating 8 and a DCT image stating 4 log the class
and the DCT key over 0..255 is applied; their twins stating 1 and 8 log nothing (seen to fail with the change reverted).

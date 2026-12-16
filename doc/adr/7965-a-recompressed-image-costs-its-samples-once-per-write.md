# 7965 — A recompressed image costs its samples once per write, and that is the verb's stated cost

Session 2970. Status: **accepted**, no change to the product. Context: ISO 32000-2 §7.4.4 (`LZWDecode`
and `FlateDecode`); `pdf_syntax::serialize::recompressed` and `Streams::DEFAULT` (ADR 0842); ADRs 5021
(a witness counts work, its clock is a hang guard) and 7901 (round 2962's slow units); the `assembly`
target's slow unit `ee3496809b6b72a090c55ac1726afa827e72dd72`.

## Context

Round 2962's replay of the `assembly` corpus met the unit at 12 s, 5.5 s alone, and took it for the
shape of `f27ace4f…` (ADR 7901), which no longer reproduces. The file is an ImageMagick page: one
`DeviceGray` image, 2216 × 3074 at 8 bits, `/LZWDecode`, 169 286 bytes of stream, and a 76 × 106
thumbnail. A call-graph profile of the target's binary (`perf record --call-graph dwarf`) puts
92.5% of the 12.3 s under `Assembly::resolved` → `recompressed` → zlib-rs `deflate_slow`, split
between the target's two `Plan::Optimize` writes (the plain one and the linearised one); the LZW
decode is 4.7%. Instrumentation (`__sanitizer_cov_trace_*`) is most of the remainder.

## Decision

**Proportional, and left as it is.** Each write decodes the image once and deflates it once: the
two callers of `Assembly::written` (`serialize`'s file writer and `write_linearized`) each walk
the slots once, `through` resolves under `Streams::Carry` so that reading a name never recompresses,
and `optimize::run` opens one sink and writes once. The decoded size is exactly what the file
states, 6 811 984 bytes = 2216 × 3074, so the work is the image's samples, once per verb that was
asked to recompress, under the chain budget `ChainBudget` already charges (`max_stream_len`).

Measured with C zlib over the same decoded samples on this machine: level 9 takes 1.50 s and
writes 129 288 bytes; level 6 takes 0.17 s and writes 179 893 — **larger than the LZW stream it
would replace**, so at level 6 `recompressed` would refuse the image and the verb would save
nothing. The nine-fold cost is exactly what ADR 0842's level 9 buys on this file, and the file is
the witness for that default rather than against it.

No budget is added. The sum over a document's streams is bounded per stream by `max_stream_len`
and in number by the objects the file holds, the same bounds every decode of the viewer runs
under; a separate budget for recompression alone would be a second number for one quantity.

## Consequences

The unit is not a regression test: nothing in it is wrong, and a time is not a property (ADR 5021).
It stays in the round's scratch beside the corpus the gate replays. A future slow unit of this
target whose profile shows `recompressed` more than once per stream per write is a defect this
ADR's reading does not cover.

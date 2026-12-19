# 8714 — The codec fork is not retirable: upstream carries one of its five commits

Session 3064. Status: **accepted**. Finding 2364-D14. Context: `deny.toml` allow-git (the fork "gives this entry back the day an upstream
release carries the five commits"); ADRs 2074, 2102, 1714, 6165, 7357; `doc/stack.md`'s image codecs row.

Checked against the crates.io archives of `hayro-jbig2` 0.4.0 and 0.5.0, `hayro-jpeg2000` 0.5.0 and 0.6.0, `hayro-ccitt` 0.5.0 and
0.6.0 and `hayro-syntax` 0.10.0 (read, not built), and the fork's five commits over upstream's 0.3.1 commit:

| commit | subject | upstream |
|---|---|---|
| `58254614` jbig2 | bounds on three symbol-dictionary loops | partly, by other means (counters, a work meter, a memory budget); no 2^28 pixel cap |
| `002ed204` jbig2 | T.88's extended generic template | yes, from 0.4.0 |
| `7e39af41` jbig2 | the arithmetic decoder tested against T.88 Annex H.2 | no (a test only) |
| `5184ea7b` jpeg2000 | exact reversible decode to 38 bits | no: 31-bit bit planes, precision above refused |
| `e491c583` jpeg2000 | `decode_reconstructed` | no |

**Decision.** The condition `deny.toml` states is not met, and the stack's rule takes no dependency change on a condition not met:
the entry stays. Two further facts for whoever reopens it: 0.5.0 changes the API this tree calls (`Page::decode` returns a bitmap
rather than driving our `Decoder`; `DecodeSettings` is no longer `Copy`), and it stops decoding where arithmetic-coded data runs out —
a behaviour to read against T.88 Annex E's decoder (§E.3.4, the byte-in procedure) before any port. ADR 1714's reason holds again on any upgrade of
the reference renderer: `hayro-syntax` 0.10.0's `unsafe` feature still turns on `hayro-jbig2?/simd` and `hayro-jpeg2000?/simd`.
Reopened when an upstream `hayro-jpeg2000` carries the exact decode.

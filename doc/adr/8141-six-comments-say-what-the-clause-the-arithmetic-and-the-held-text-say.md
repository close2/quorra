# 8141 — Six comments say what the clause, the arithmetic and the held text say

Session 2992. Status: **accepted**. Findings 2482-I06, I08, I09 and 2484-P03, P04, P05. Context: ADR 3537 (ITU-T H.264 is held),
ADR 0251 and ADR 0484 (the process-ink cube's mean), CLAUDE.md principles 4 and 5.

## Decision

Six comments are corrected to what the clause, the arithmetic or the held text says. No code, test or value moves.

1. **I06.** The interpolation error of 128 samples of `0.5 + 0.5 sin(24πv)` is `h²/8 × max|f″|` with `h = 1/127` and
   `max|f″| = 0.5 (24π)²`: 0.022 of full scale, 5.6 levels, not 0.044 and eleven. It is reached at the crests and troughs
   and is zero at the inflections. The scene's page comment and the test's tolerance and sample-point comments say so; the
   three-level tolerance still separates it from the under-a-level error at one cell per pixel.
2. **I08.** The page is y-up, so the squares at page y 10 to 95 are the lower row: the axial band is bottom left, the
   nested circles bottom right, the mesh top left, the sampled shading top right. `BACKGROUND_STROKES` names the rows as
   the upper row first. The render-gpu probe at device (15, 15), page (15, 185), is in the mesh's quadrant, not the axial's.
3. **I09.** `four_component_page` and the own-blending-space scenes are checked against the clause's arithmetic for the
   blend and the averaging, and against `PROCESS_INKS`, the fixture's own table, for every absolute level. The quarter-ink
   pixel of `group_constructions` is computed through the conversion the backend resolves through, and says so; the
   half-ink pixel has ADR 0251's independent band. An independent figure for the quarter is a test, not a comment.
4. **P03.** A unit is `frame_bits / gcd(frame_bits, 8)` bytes. It fits the run's 262,144 bytes when the frame is a multiple
   of eight bits (at most 262,140); a frame of an odd or half-byte number of bits (65,535 channels of 31 bits is a unit of
   2,031,585 bytes) can pass it, and the run is then one unit, refused by the wire's limit in the wire's terms. A refusal in
   Table 305's terms is a repair, left to a round that may add one.
5. **P04.** ITU-T H.264 is held (`doc/ITU-T-H.264-202606.pdf`, ADR 3537). The output-order paragraph cites it and does not
   quote it: bumping is C.4.5.3, and the bound on `max_dec_frame_buffering` is `MaxDpbFrames`, itself at most sixteen
   (A.3.1 item h, A.3.2 item f).
6. **P05.** ISO/IEC 14496-12:2012 §3.1.16 defines a sync sample as one starting a new independent sequence, and does not
   say "from which decoding may start". The sentence is a paraphrase without quotation marks and cites the clause.

## Consequences

The P03 refusal in the format's own terms, and a figure for the quarter-ink pixel that does not pass through the code under
test, are not done: each adds behaviour or a test, and each is for a round that decides it.

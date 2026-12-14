# 7270 — A mark drawn whole-pixel paints every pixel it meets, and §10.7.4's departure is read again

Session 2883, a clause round. Status: **accepted and built** (`render_cpu::scan::aliased::runs`,
`Edge::columns_through`, `cancelled`; `crates/render-cpu/tests/all/scan_conversion_aliased.rs`).
Row: §10.7.4 (`departed`). Context: ADRs 0025, 0738, 1082, 1560, 2330 and 2331, which decided the
departure, and the 51 later ADRs `cargo run -q -p conformance --bin departures` lists, read by three
Sonnet readers (17 each); ADRs 5767 and 5797, which built the converter this changes.

**Amended by ADR 7302 (session 2891): decision 2's cancellation is withdrawn; every stated edge counts, so a subpath that retraces itself and a spike paint the pixels their boundary passes through, as §10.7.4's NOTE 1 reads the clause.**

## The reading

§10.7.4: "A shape shall be scan-converted by painting any pixel whose half-open square region
intersects the shape, no matter how small the intersection is." Departure (1) is that every backend's
anti-aliased branches paint a crossed pixel at its area instead, and ADR 1560's reason is coverage:
a partly covered pixel partly painted.

None of the 51 ADRs weakens a reason for departures (1) to (3), for the retraced subpath or for
ADR 0556's sampled lane, and none records an owner answer against them. A2215 (ADR 6191) keeps cost
figures out of the note. A559 (ADR 2564) and A1086 (ADR 3761) agree with what the note says. Three
ADRs add residues the note had not stated: ADRs 3334 and 3495 (a dash pattern past `MAX_DASHES`
drawn at its coverage), ADR 6285 (a path past `MOST_EDGES` refused by name) and ADR 6757 (a windowed
raster's reduction averaged from the window's first sample). One finding changes the argument.
ADRs 5767 and 5797 kept centre sampling in `scan::aliased` "inside departure (1)", and ADR 5767 said
the clause's own aliased rule "would be a change to that decision, and is not taken here". That
converter paints a pixel whole or not at all, so departure (1)'s reason does not reach it. Leaving
empty a pixel the shape crosses off its centre was a departure nobody had argued.

## Decision

1. **Departures (1) to (3), the retraced subpath and the sampled lane hold as argued.** The row stays
   `departed`.
2. **A render asked for without anti-aliasing, and a mark past the range, paint the clause's
   pixels.** A pixel is painted where its centre lies inside under the fill rule, or where an edge of
   the flattened shape crosses its open square. An edge has the inside on one side, and the half-open
   shape keeps an edge lying along a square's side from counting. Edges stated twice in opposite
   directions are cancelled first, since they change no winding and a retraced subpath encloses
   nothing (ADR 2330). Edges that only partly coincide in opposite directions still count, so a
   zero-width spike on a path with area elsewhere can paint the pixels along it; that residue is
   named in the module comment. The clip follows, because `mask_fill` takes the same runs: "the
   clipping region consists of the set of pixels that would be included by a fill operation".
3. The note states the whole-pixel paths and the three residues, and its "every backend
   anti-aliases" now reads as the anti-aliased branches.

## Cost (principle 2's rule)

Instructions per draw under callgrind (`RAYON_NUM_THREADS=1`, four draws less one, divided by
three), a probe page of 4 000 small oblique triangles at 1275 × 1650 drawn with anti-aliasing off:
147.1 M before, 178.0 M after (+21%). The added work is one more walk, per row, of the edges whose
rows reach the row's band, plus a sort that groups equal edges. The anti-aliased path does not take
this branch, and nothing on the launch or turn path asks for an aliased render (ADR 5797).

## Evidence

The new file's six tests derive every expected pixel from the clause: for a convex shape, a pixel
whose square the shape keeps a positive area of (Sutherland–Hodgman, by hand); for rectangles, the
pixels read off their edges. Against the converter before this change, five fail (the sliver, the
triangle, the rectangle's ceiling row, the ring's hole edge, the clip) and the retraced subpath
passes. After it, all six pass, and so do `aliased_past_the_range`'s strip and window invariance,
`headless_render`, `page_past_the_tile` and `drawn_ahead_in_strips`.

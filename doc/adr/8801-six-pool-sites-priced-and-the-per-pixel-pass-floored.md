# 8801 — Six pool sites priced, and the per-pixel pass floored

Session 3075. Status: **accepted, built** (`render-cpu`'s `strips::finish_rows` and
`PIXEL_PASS_POOL_PIXELS`; figures beside `pdf-render`'s `StripInputs::replay_ratio`, `pdf-model`'s
`unpack_matted_eight_bit_device`, `opacity_multiplied_in_place` and `sampled_grid`). Audit 2327
finding H11; principle 2 and "On the tension between 2 and 4".

## The measurement

Each site's own function, called from a thread outside the pool, against the same call inside a
one-thread pool (no hand-off, no split), on a small and a large input; four rayon threads, as every
gate runs under `tools/bounded.sh --lock --clock`. The machine was loaded (load average 40 to 108 on
32 cores, four lanes building), so each figure is the fastest of 61 runs of a short loop — the
closest a loaded machine comes to an idle one — and the medians, which the load inverted at several
sites, are not used. The probes were temporary tests and are not kept.

| site | small input | pool / one thread | large input | pool / one thread |
|---|---|---|---|---|
| `finish_rows` (both callers) | 128 × 128 | 26 / 11 µs | 1192 × 1684 | 0.70 / 2.2 ms |
| | 300 × 424 | 69–81 / 80–88 µs | 600 × 848 | 143–190 / 309–342 µs |
| `replay_ratio` | 100 commands, 1 piece | 2.0 / 1.9 µs | 40 000, 10 pieces | 454 / 788 µs |
| `unpack_matted_eight_bit_device` | 256 × 256 (its floor) | 0.54 / 0.92 ms | 2048 × 2048 | 24 / 63 ms |
| `opacity_multiplied_in_place` | 512 × 512 (its floor) | 378 / 475 µs | 2048 × 2048 | 6.9 / 9.4 ms |
| `sampled_grid` | 33³ (fixed) | 1.08 / 1.81 ms | 17⁴ (fixed) | 1.58 / 3.68 ms |

## The decision

**Only the per-pixel pass loses on a small input**, and it is one pass written twice
(`CpuRasterizer::rasterize` and `glimpse`). It is one function now, `strips::finish_rows`, which
runs on the calling thread below 2¹⁷ pixels — the crossing sits at about 300 × 424 — and on the pool
above. Splitting changes no byte, so the floor changes none either.

The other five need no floor, and each says why beside it: `replay_ratio` on a list of one piece is
run on the calling thread by rayon itself (a single item is never handed off); the two matte routes
are reached only at `MATTE_TABLE_FLOOR` pixels or more, where the pool already wins — the audit's
16 × 16 image does not reach them; the mask multiply's floor, measured on colour conversion, holds
for it as well; and `sampled_grid`'s side is a constant, so there is no small input.

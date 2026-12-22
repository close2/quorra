# 9350 — The PNG predictor's rows are a function of their own

> **Amended by ADR 9808**: the row's `open_kinstructions`, `open_heap_mib` and `peak_anon_mib` are
> retaken (`doc/questions/A2644`).

Session 3144. Status: **accepted** (2026-12-21). Answers ISO 32000-2's `open_kinstructions` row of
`doc/checks/launch-path.toml`, which main's launch walk read above its band, and leaves that row
under it (`doc/questions/Q2644`). Code: `crates/pdf-syntax/src/filter.rs` (`unpredict_png_rows`).
Amends nothing of ADR 9128, whose `Arc` it keeps.

## Where it moved

Round 3131's walk read the open at 19 038.3 thousand instructions against 18 503 .. 18 878, and at
18 701.7 on `6c8c7b458`. Release builds of both, the open counted by the walk's own command
(callgrind, cleared environment, this program's object) and diffed by function: the whole
+336.9 thousand is `decode_with_parms_reported` (5 601.9 → 5 938.7), into which `apply_predictor`
is inlined. Counted by instruction, its per-row block went from 38 instructions to 41, and
ISO 32000-2's cross-reference streams have 112 269 predicted rows: 3 × 112 269 = 336.8 thousand.
The three are a `sub`/`mov` pair and the rows' remaining length spilled to the stack.

**The commit is `552df04f5` (ADR 9128)**, the only change to `pdf-syntax` in
`6c8c7b458..04b25a283`: the output became the `Arc` handed on, made by collecting `repeat_n`, rather
than a `Vec` copied into one. The caller then held that `Arc` across the row loop, and the register
allocator of the fat-LTO build gave the loop one register fewer. The C library's side moved too and
is not counted: `memcpy` −649 thousand (no copy out of the `Vec`), `memset` +613 thousand (the
zeroed `Arc`, where `vec![0; n]` had taken zeroed pages). `pdf-syntax`'s own `callgrind_open`
example, built alone, does not show it (36 and 35 a row, the other way round): the cost is where
the loop lands inside one large function, not the loop.

## The decision

The row loop is `unpredict_png_rows`, `#[inline(never)]`, given the data, the output slice and two
lengths: what the caller holds can no longer decide what the loop keeps in registers, and an edit
beside it cannot move the row again. It costs one call per stream. Counted the same way on
`round-3131` with this change: **18 365.1 thousand**, 33 instructions a row; the function is
5 264.5 thousand and `decode_with_parms_reported` keeps 0.6.

## What it leaves

That is 336.6 thousand under `6c8c7b458` and 137.9 under the band's floor, and the allocation floor
round 3131 named stays under its own (`open_heap_mib` 1.58 against 1.99): that is ADR 9128 doing what
it says — the predicted stream held once — and not a defect. (`peak_anon_mib` read 13.45 against 13.5
on round 3131's tree and 13.7, inside its band, in the gate run: it is a process high-water that moves
by a fraction of a MiB between runs.) The open and the heap are the program becoming cheaper, which
this file's rule answers by retaking the band; this round was not given that, so the question is
`doc/questions/Q2644`.

## Reopening

The row out of its band again in `decode_with_parms_reported` or `unpredict_png_rows`: diff the
open's profile by function and by instruction against the commit that last held it.

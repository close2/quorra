# 8564 — Every processor buffer is reserved before it is written, and `Allocation` says what was refused

Session 3044. Status: **accepted**. Finding 2476-C04. Context: `crates/render-cpu/src/buffer.rs`, `lib.rs` (`CpuRasterError`), `groups.rs`, `strips.rs`, `encode.rs`, `soft_mask.rs`, `mask_cache.rs`, `image.rs`.

## What was wrong

`CpuRasterError::Allocation` promised a recovery from an allocation the crate never made fallibly: `tiny_skia::Pixmap::new` aborts inside `vec!` when memory cannot be had, and returns `None` only for a zero side or a `usize` overflow. A 2^24 × 2^24 target passes each side's bound and aborted the process. Six other places returned `Allocation` for a window outside its surface or a band past its pixmap.

## Decision

`buffer::pixmap` and `buffer::mask` reserve with `try_reserve_exact`, fill and hand the bytes to `tiny-skia`; every site that answered `Allocation` uses them. `Allocation`'s message names the bytes refused. The misplacements are `CpuRasterError::Misplaced` (new, the enum is `#[non_exhaustive]`). The fill costs nothing measurable: 4.7 ms against 4.7 ms at 1192 × 1684 and 30.7 against 30.8 ms at 3840 × 2160 against `vec![0; len]` plus touching every page (200 repetitions, release). What stays outside the crate is a reservation an overcommitting kernel grants and later cannot back.

## Tests

`buffer::tests::a_target_past_what_can_be_reserved_is_refused_by_name` (before: abort) and `an_empty_side_is_misplaced_not_unallocated`.

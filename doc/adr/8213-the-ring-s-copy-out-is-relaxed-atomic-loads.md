# 8213 — The ring's copy out is relaxed atomic loads

Session 3001. Status: **accepted**; its cost to `bug1815476.pdf`'s first frame, 3.3 % more
instructions, taken by the owner with that row's band widened (`doc/questions/A2502`). Amends ADR 3515 decision 3's first bullet. Owner's answer
`doc/questions/A2486` (Q2486, from round 2985 on finding 2485-O09). Context: ADRs 3513, 3515, 4502;
`crates/inherited-descriptors/src/shared_mapping.rs`; `crates/confined-transport/src/ring.rs`.

## What was wrong

`Reader::copy_out` copied a slot out of the ring with `std::ptr::copy_nonoverlapping`. ADR 3515
argued it from two facts — the host forms no reference into the mapping, and `u8` has no invalid
value — and both are about *what arrives*. Neither makes the copy race-free. Rust's abstract
machine, which takes C++20's memory model, calls two accesses to one location a data race when at
least one is a write, at least one is not atomic, and neither happens before the other, and a data
race is undefined behaviour whatever the type. The worker writes the mapping whenever it likes —
it is the untrusted side, and the contract binds only a worker that keeps it — so a plain copy made
while it writes is that race. What the copy stood on was a position: the writer's stores are
another process's, which the compiler never sees. That is true of today's compilers and is not a
promise of the language, and the host is the side that reads what an untrusted process wrote.

## Decision

1. **Every byte of the range is read by a relaxed atomic load**: one `Word` load for each aligned
   word of the range, and an `AtomicU8` load for each byte of the unaligned head before the first
   word and the tail after the last. The range is viewed, in one `unsafe` block, as three shared
   slices of atomics; the loops that copy are safe code. A race between atomic accesses is defined,
   and each load returns a value the location held.
2. **`Word` is `AtomicU64` on every 64-bit target** — every target this tree builds — and
   `AtomicU32` on a 32-bit one. The host's mapping is read-only, and `std::sync::atomic`'s section
   on read-only memory defines only "sufficiently small" relaxed loads there: eight bytes on
   `x86_64` and `aarch64`, four on their 32-bit relatives, where a wider load may be carried out by
   an instruction that writes. So the code makes no other operation through these slices.
3. **Relaxed is enough, because the loads order nothing.** The worker writes a slot, then writes the
   item that names it to the pipe; the host reads that item, then copies the slot, then writes the
   grant that hands the slot back (`confined_transport::stream`, "a grant is also a lease"). Those
   are system calls on one pipe, and they are what orders the data. A worker that writes a slot
   outside its lease gains nothing from an ordering either way: the bytes need only be free of
   undefined behaviour, and every frame's contents are validated after the copy.
4. **The `unsafe` stays where ADR 3515 put it**: one lift on `copy_out`, one `unsafe` block in it,
   as `tests/callers.rs` pins. Its SAFETY comment states the range check, the three spans' cover of
   the range, the middle's alignment (a multiple of the word past a page, and an atomic's alignment
   is its size), the empty-middle case, bit validity, and the read-only rule.
5. **The measurement stays in the tree**: `crates/inherited-descriptors/examples/copy_out_throughput.rs`
   moves 1 GiB per run through a four-slot mapping in five slot shapes, nine runs a shape. A later
   round re-runs it when the copy or the ring's slot sizes change.

## Throughput, before and after

Measured on the shared server (AMD EPYC 7301, load average 23–30 from other lanes), so each binary
was run five times, alternating before and after; each cell is the median of the five runs'
medians in GB/s, and the range is those five medians'.

| slot | before (`copy_nonoverlapping`) | after (atomic loads) | change |
|---|---|---|---|
| 1080p RGBA frame (8.3 MB) | 2.29 (1.2–5.2) | 2.52 (1.4–5.0) | none measurable |
| 1 MiB | 7.84 (2.4–21.2) | 8.65 (4.2–13.8) | none measurable |
| 64 KiB | 22.95 (16.1–38.5) | 16.80 (9.9–19.9) | −27 % |
| 4 KiB | 39.25 (37.2–40.7) | 19.42 (18.7–20.0) | −51 % |
| 64 KiB, 3 in and 5 short | 20.29 (15.4–28.4) | 11.82 (7.8–12.9) | −42 % |

**The cost, written down.** Where a slot is larger than the cache — a video frame, the ring's reason
for being (RFC 0012 section 5.1) — the copy is bound by memory and the two are the same. Where it
sits in cache the copy is half as fast: `memcpy` moves 32 bytes a load with vector registers, and
the compiler will not widen or merge atomic loads, so this copy moves eight. A 64 KiB slot costs
about 3.9 µs instead of 2.9 µs, beside the two pipe system calls each slot already costs. Four
loads a step, unrolled, measured no faster and was not kept.

## The obvious next questions, not changed here

- **The writer.** `Writer::region_mut` hands the worker a `&mut [u8]` of a slot, and the worker
  writes it with plain stores. Within the worker's own process nothing else touches those bytes, so
  its side of the model is a single thread's; seen across the two processes, plain stores meet the
  host's atomic loads, and C++'s model does not define mixing atomic and non-atomic accesses to
  one location. A2486 names the read side only. Whether the worker should store through atomics
  too is a question for the owner, and its cost is the frame's write in place.
- **Windows.** `windows_sandbox::SharedSection::copy_out` is the same `copy_nonoverlapping` from a
  read-only view the worker writes, under the same argument ADR 3515 made; A2486 names the Linux
  copy only.

Miri cannot test this: it refuses file-backed mappings, and it models no second process, so no
test can show the race either way. The regression set is `confined-transport`'s ring tests and
`shared_mapping`'s own test of every head, word and tail split (offsets and lengths 0, 1, 7, 8, 9,
and two page-crossing spans), checked byte for byte.

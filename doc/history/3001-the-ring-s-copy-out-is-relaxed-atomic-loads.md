# 3001 — The ring's copy out is relaxed atomic loads

2026-12-17, `pdf-viewer-lane5`, branch `round-3001` on `main` `30d7160ce`. ADR 8213 (8214 to 8220 unused); no question.
The owner's A2486, on Q2486: the host's copy of a ring slot becomes a copy the abstract machine defines.

- **Measured first**: `crates/inherited-descriptors/examples/copy_out_throughput.rs` moves 1 GiB a run through a
  four-slot shared mapping in five slot shapes (a 1080p RGBA frame, 1 MiB, 64 KiB, 4 KiB, 64 KiB three bytes in and five
  short), nine runs a shape, median and range in GB/s. It stays in the tree for the next change to the copy or the slots.
- **The change** (`shared_mapping::Reader::copy_out`): every byte is read by a relaxed atomic load, `AtomicU64` over the
  aligned middle and `AtomicU8` over the head and tail, through three shared slices of atomics made in the one `unsafe`
  block ADR 3515 allows; the copying loops are safe code. The word is pointer-sized (`AtomicU64` on every 64-bit target)
  because `std::sync::atomic` defines loads of read-only memory only up to that width. Relaxed is enough: the pipe's item
  and grant order the slot, and the bytes are validated after.
- **Throughput** (five alternating runs of each binary on a loaded server, median of medians): frame 2.29 → 2.52 GB/s and
  1 MiB 7.84 → 8.65, no change measurable; 64 KiB 22.95 → 16.80 (−27 %), 4 KiB 39.25 → 19.42 (−51 %), unaligned 64 KiB
  20.29 → 11.82 (−42 %). Bound by memory past the cache, half `memcpy`'s rate inside it. Unrolling four loads measured
  no faster and was not kept. The cost is in ADR 8213; the slowdown past 10 % is reported to the orchestrator.
- **Tests**: `shared_mapping`'s every head, word and tail split (offsets and lengths 0, 1, 7, 8, 9, two page-crossing
  spans) byte for byte, and a range past the mapping. Miri: not run to completion — it refuses file-backed mappings and
  models no second process.
- **Left, in ADR 8213**: the worker's plain stores through `Writer::region_mut`, and Windows' `SharedSection::copy_out`,
  the same plain copy; A2486 names neither.
- **Ledger**: no row moved (no clause). No owner audit file was edited. No teaching stage names the files.

**Gates.** `final.sh` (`-p` over `inherited-descriptors` and all 39 of its reverse dependencies, plus fuzz): fmt 0, clippy 0,
bins 0, Windows lint 0, nextest 0 (9 878 of 9 878, 91 skipped; audit-diff failed 0, expected 0), fuzz 0, rustdoc 101 (a
private intra-doc link to `Word` in `copy_out`'s doc), conformance 100 (this paragraph's placeholder only); the two stamps
equal. The link became plain text, a doc-comment change only; rerun on that source: fmt 0, clippy of
`inherited-descriptors` 0, its nextest 0 (6 of 6), rustdoc of the whole set 0. Conformance alone, rerun on this record:
0 (559 of 559).

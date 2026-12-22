# 6061 — A test whose subject is a count bound declines the interpreter by itself

> **Amended by ADR 9807**: `miri (pdf-syntax)`'s ceiling is 50 minutes, about twice what the job takes with
> `filter.rs`'s deflate tests back under the interpreter (`doc/questions/A2636`).

Session 2732. Status: **accepted**.
Context: ADR 0450 (no `--skip` in the workflow; each test declines by itself), ADR 0463 (a sampled
sweep under `cfg!(miri)`), ADR 2024 (each ceiling about twice a healthy run).

## Context

CI's `miri (pdf-syntax)` job was cancelled at its 30-minute ceiling in every full run on main
(jobs 149138673227 and 149083585219 of runs 48542703358 and 48526755682). Each log, read by the
gap between one printed result and the next, gives the same picture: 154 of the 175 tests finished
in 510 s, the slowest `an_lzw_pump_and_the_whole_decode_agree` (283 s) and
`the_log_is_bounded_per_class` (139 s); then nothing for twenty minutes after
`a_number_trees_pairs_come_back_in_order`, the twenty-one tests after it unprinted.

Run here with `--report-time` (nightly miri of 2026-11-02), eighteen of the twenty-one took 308 s:
seventeen cheap (`walk`'s two DAG tests 11 s and 22 s, the rest about a second) and
`a_stream_sections_free_records_keep_no_room_after_the_read` 259 s. The three left are
`tree.rs`'s walks through `shared_leaves`: `leaves_that_share_one_array_read_it_once` passed nine
minutes without finishing, and `a_walk_past_its_bound_keeps_the_pairs_before_it_and_names_the_cut`
reaches `MAX_TREE_PAIRS` (2^20) pairs through 4096 leaves — the twenty minutes CI saw.

## Decision

- The three `shared_leaves` tests carry `#[cfg_attr(miri, ignore = …)]` with the reason, and the
  helper's comment says why for all three: the subject is a count bound, reaching it is the test,
  and the walk's code is what the small trees take. Miri is there for aliasing and undefined
  behaviour (ADR 0450); what is skipped is arithmetic.
- `a_stream_sections_free_records_keep_no_room_after_the_read` stays as it is: its 100 000 records
  fit the ceiling, and `xref.rs` is under two stamped teaching stages (one in a walk another lane
  holds), which a test-only edit would owe a re-read. Its plant could be 1000 records under
  `cfg!(miri)` — the claim is a capacity of exactly zero — the next time the file is opened.
- The workflow's comment names the declination and the sampled plant; the ceiling stays 30 minutes.

## Consequences

- Expected job: about 2 minutes of build and about 11 of tests. Run here whole (the cross-reference
  plant at 1000 records while it was tried), 155 passed and 20 ignored in 977 s with a probe beside
  it, to which the unscaled plant adds 259 s; the tests CI and this machine both timed ran 1.6 to
  1.9 times slower here (`an_lzw_pump_and_the_whole_decode_agree` 533 s against 283 s), so CI's
  is about 1236 / 1.8 ≈ 690 s, and the 30-minute ceiling is again about twice a healthy run.
- The LZW and repair-log tests stay under the interpreter: bounded, and the LZW one's one-byte
  window over a bomb is a memory route worth the interpreter's time.
- A future bound test built on a 2^20 plant owes the same attribute; nothing but this job's ceiling
  would say so, and the job's log is where a round reads it.

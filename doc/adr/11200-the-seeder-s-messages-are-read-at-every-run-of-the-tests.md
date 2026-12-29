# 11200 — The seeder's messages are read at every run of the tests

Status: accepted. Session 3480. Closes 3379-N1.
Code: `fuzz/seed_confined_wire.py`; `crates/viewer-confined/src/protocol/tests/seeds.rs`; `wire::answer_behind`; `fuzz/fuzz_targets/confined_wire.rs`.

`fuzz/seed_confined_wire.py` writes the first inputs of the target `confined_wire` by asking a real worker every question. It stopped where a question had no entry,
which is right, and twelve had none. It runs only where somebody seeds the fuzzer, so nothing said so, and the target ran over an empty corpus.
Four more things had moved under it. A worker asks its host for a font a page does not embed, and the seeder took that for the answer; the greeting is eight bytes longer, and `Command::Open` and `Command::View` each state one thing more. So it read its first
answer out of the wrong place, and would have opened no document and said so in passing.

- **The seeder has an entry for all of them**, and anything the worker refuses ends it. The greeting's length is read out of the source, as its magic is.
- **`--messages` prints the bytes of every question and of the commands before them without a worker, and a test of `viewer-confined` decodes each.** A question added without an entry, or whose bytes move, is
  red in the change that does it. The bytes stay written by hand, as the second implementation of the format they are (ADR 0223).
- **The target reads each input behind a page of pixels too**, because a page named again and pixels that changed are read against the answer before.

Rejected: writing the seeds out of the Rust encoder. It would agree with itself whatever the format became.

# 9230 — The deflate tests run under Miri on inputs sized for the interpreter

Session 3129. Status: **accepted, built** (`pdf-syntax`'s `filter::tests`, seven tests sized under
`cfg!(miri)`, the note above `mod tests`). Closes `doc/todo/52`, which is deleted. Context: ADRs
0450, 0463, 4019, 6061; review 2364 finding D01.

## The question

Ten tests in `filter.rs` declined to run under Miri because `zlib-rs` 0.6.6 freed its state through
a pointer both aliasing models reject. 0.6.9, which `Cargo.lock` pins, fixes it (ADR 4019), so the
reason was stale. Taking the ten attributes off was not the whole change: with all ten running, one
of them was still interpreting after twelve minutes, against `miri (pdf-syntax)`'s thirty-minute
ceiling over a healthy run of about seventeen and a half. ADR 0463 offers two answers for a test the
interpreter cannot afford: a plant whose size is not its claim is made smaller under `cfg!(miri)`,
and one whose size is its claim declines for its own cost.

## What the interpreter charges for

Each test was run alone under Miri on this machine (load 40 to 90), and Miri's progress reports
were read as a sampling profile. Two things cost, and neither is the payload as such:

- **A turn of a pump**, about five milliseconds. The cost is linear: a hexadecimal decode through a
  one-byte window took 9.4 s, 18.7 s and 37 s on 1.8, 3.6 and 7.2 KB. A one-byte window is one turn
  a byte, so two megabytes through one, nine times over, is days.
- **Encoding**, because `zlib-rs` compares a match a byte at a time where the processor uses SIMD:
  `deflated` at the best level costs about eight seconds a kilobyte, and 128 KiB of one byte ran past
  eight minutes even at the fastest level.

## Decision

All ten run under Miri. Three are unchanged (`flate_round_trips`, `flate_falls_back_to_raw_deflate`
and the stored-block cut, each under two seconds of test time). Seven take a smaller input under
`cfg!(miri)` and keep every window and every arrangement; each doc comment says which shape the
smaller input keeps and which it gives up:

| test | on the processor | under Miri | given up under Miri |
|---|---|---|---|
| `an_inflate_never_buys_a_buffer_past_the_bound` | 4 MiB, bound 64 KiB, best | 16 KiB, bound 8 KiB, fast | nothing: the last step of the ladder is still the one `reserve` doubled past |
| `every_pumpable_chain_agrees_with_the_whole_decode` | 40 000 entries (2 MB) | 7, one of each kind (about 350 B) | crossing a link, filling `LZWDecode`'s table |
| `a_chain_reports_the_damage_the_whole_decode_does` | 20 000 words | 500 | a turn of the link before the damage |
| `a_raw_deflate_stream_behind_an_armour_still_falls_back` | 30 000 words | 500 | a link that filled before the rewind |
| `a_whole_stream_under_a_wrong_check_value_is_not_a_prefix` | 9 000 words | 150 | nothing: the last block and the trailer are the claim |
| `a_stream_flushed_and_never_finished_is_whole` | 9 000 words | 150 | nothing, for the same reason |
| `a_deflate_stream_that_broke_is_still_corrupt` | 9 000 words | 900 | nothing: the contradiction is five bytes in |

What is given up is a claim about lengths, and Miri answers questions about memory; the full-size
test makes the length claim on every other gate. Where a full-size test asserts its length shape
(`deflate.len() > LINK`), the assertion is kept and passes vacuously under Miri, saying so.

The two bombs (`an_lzw_bomb_costs_the_window_rather_than_its_decode`,
`a_bomb_behind_an_ascii_armour_costs_the_window`) keep their declinations for cost, as ADR 0463 left
them. CI's line is unchanged and its ceiling is not raised (ADR 6061).

## What it costs

The seven run under Miri on inputs no producer writes, so a defect that needs a long input to show
itself under the interpreter is out of its reach. The interpreter is pointed at `zlib-rs`'s unsafe
and the pump's buffers, and both are exercised at every size taken here. The measured times are in
`doc/history/3129-the-deflate-tests-run-under-miri-on-inputs-sized-for-the-interpreter.md`.

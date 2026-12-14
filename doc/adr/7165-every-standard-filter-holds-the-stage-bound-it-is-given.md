# 7165 — Every standard filter holds the stage bound it is given

Session 2870. Status: **accepted** and **built**. Context: ADR 7134 (its last section names the gap),
ADRs 3949 and 0306; ISO 32000-2 §7.3.8.2 Table 5, §7.4 Table 6, §7.4.2, §7.4.10. Code:
`crates/pdf-syntax/src/filter.rs` (`ascii_hex`, `crypt`). Tests:
`crates/pdf-syntax/tests/every_stage_holds_the_bound.rs`.

## Context

`ChainBudget::decode_stage` runs a chain's next stage under what the stages before it left, and
learns that a stage passed it only from the stage: a decoder that never compares its output with
`Limits::max_stream_len` is charged without being refused. The survey of every filter
`decode_reported` runs, Table 6's order:

| filter | clause | bound before | after |
|---|---|---|---|
| `ASCIIHexDecode` | §7.4.2 | **none** (a 2:1 contraction, so "no file can inflate through it") | checked per byte emitted |
| `ASCII85Decode` | §7.4.3 | checked per group | unchanged |
| `LZWDecode` | §7.4.4.2 | checked per code, the pending entry included | unchanged |
| `FlateDecode` | §7.4.4.1 | a ceiling of the bound plus one byte | unchanged |
| `RunLengthDecode` | §7.4.5 | checked per run | unchanged |
| `Crypt` | §7.4.10 | **none** (a pass-through) | checked against the input's length |
| `CCITTFaxDecode`, `JBIG2Decode`, `DCTDecode`, `JPXDecode` | §7.4.6–§7.4.9 | not run here (`Unsupported`); the sandbox's pixel and sample bounds | unchanged |

A predictor (§7.4.4.4) only removes bytes, so it adds no case. The windowed route (`Pump`) holds no
output: its bound is the reader's count of what the window has delivered.

The contraction argument holds for a first stage only, whose input is raw bytes the parser bounded.
A later stage's input is an earlier stage's output, and under one chain budget a contraction of a
stage that spent most of the budget still passes what is left: `[/FlateDecode /ASCIIHexDecode]`
over 8 193 hexadecimal digits decoded whole under a bound of 10 000. `Crypt` passes the raw bytes
through, and a caller may run a chain under less than the document's bound — the decoded-stream memo
does, to learn whether a decode outgrows what it would keep — so its stage too handed back more than
it was given.

## Decision

Both stages check the bound the others keep and refuse with the same `FilterRefusal::TooLarge`;
`ChainBudget` then names the chain's bound, as for every stage. The image codecs keep the bound
their own worker states, because their output is samples whose size the image dictionary states
(§8.9.5) and a process boundary carries no `Limits`.

## Consequences

- One test per filter, each overrun planted on that filter behind a `/Crypt` stage that spends
  exactly the raw length, each with a control at the sum; the `ASCIIHexDecode` and `Crypt` tests and
  the document test failed with the two stages unchecked, and the other four passed (round 2866's
  trap: an overrun on a stage that does not check proves nothing).
- The `pdf-archive` test of ADR 7134 that planted its overrun in front of the ASCII stage still
  holds; it no longer needs to.

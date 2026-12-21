# 9135 — A rebuilt structure reaching a stream whose decryption failed refuses the conversion by name

Status: accepted. Session 3117. Builds on ADR 2502 (the recovered structure written out) and ADR 9102 (stage 3's
answer to the same stream).
Clauses: ISO 32000-2 §7.6.2, §7.6.6 (Table 25), §7.4.10 (Table 14).

## Context

`recovered::rebuild` serializes the structure this reader recovered and reopens it before the conversion goes on over
it. Where the source carries a stream §7.6's decryption refused — held empty, `decryption_failed` — the serializer refuses
it with `SerializeError::Undecrypted`, and the rebuild turned that into `Refusal::Assembly`, exit 2: a file the program
could not write. ADR 9102 had answered the same refusal in stage 3 as the document's refusal by name.

## Decision

`rebuild` answers `Rebuilt::Recovered` or `Rebuilt::Undecrypted` (the source object the slot stands for), and `run_pass`
turns the second into the `Declined` stage 3 writes for it, through the same `declined_undecrypted`, against the source:
nothing written, exit 4. Nothing is decided, because there is no rebuilt document to decide over, so the conversion it
returns is the one before deciding over the source — what it met and could not check, every decision list empty.

## Consequences

`tests/archive/recovered.rs` builds a source whose `/Root` names no dictionary and whose one page's content stream names a
crypt filter no `/CF` defines, and asserts at every target one refusal naming object 4 0, no output and nothing decided.

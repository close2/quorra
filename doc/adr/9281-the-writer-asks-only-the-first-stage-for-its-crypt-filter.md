# 9281 — The writer asks only the first stage for a stream's crypt filter

Status: accepted. Session 3135. Answers review 2388's Y20. Clauses: ISO 32000-2 §7.4.10, §7.6.2.

## Context

§7.4.10: "The Crypt filter shall be the first filter in the Filter array entry." The reader asks
only the first stage (`Document::stream_filter`), so `[/FlateDecode /Crypt]` is decrypted under
`/StmF` and its chain refused by name. The whole-file writer's `method` took a `/Crypt` stage at
any position and encrypted the stream by that stage's `/Name`; where the name was `Identity`, a
stream the source held under `/StmF` was written in the clear into an encrypted output.

## Decision

`method` takes the crypt filter from a first `/Crypt` stage only. Any other stream goes under
`/StmF` (or `/EFF`, or the metadata rule), which is what the reader of the output will decrypt it
with. `a_crypt_stage_that_is_not_first_does_not_choose_the_copys_filter` is the test.

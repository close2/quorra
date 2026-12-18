# 8413 — A whole copy's encryption dictionary is made direct within bounds

Session 3026. Status: **accepted**, built in `crates/pdf-syntax/src/document/encryption.rs` (`Expansion`,
`fresh_handler`) and `crates/pdf-syntax/src/write.rs` (`Unexpanded`, `FreshCopyError::EncryptionDictionary`). Answers
review 2471's M01. Tests: `pdf-syntax` `encryption_fixtures::a_cycle_under_the_encryption_dictionary_is_refused_by_name_for_a_copy`,
`a_shared_object_under_the_encryption_dictionary_is_carried_in_both_places`,
`a_stack_of_shared_objects_is_refused_by_the_copys_budget`,
`a_deep_direct_nest_under_the_encryption_dictionary_is_carried_whole`.

## Context

ADR 4219's whole copy states the source's encryption dictionary with every value direct. The copy was made by expanding
each reference in place with only a depth of 64 as a bound, and the depth cut a value to `null` without a word. A key
that Tables 20, 21 and 27 do not name is never read at open, so `9 0 obj [9 0 R 9 0 R]` under it opened and drew
normally. When the reader asked for the copy, it expanded to 2^64 values. That copy is offered for exactly the file ADR
4172 refuses an update to.

## Decision

`Expansion` keeps a seen-set in two halves. The objects whose expansion is under way are held on the path, and a
reference back to one of them is refused by name as §7.3.10's cycle (`Unexpanded::Cycle`). Each object already made
direct is memoised, so an object that two values share is read and expanded once. The values the copy writes are
counted against `MAX_EXPANSION_NODES` (65 536), including a memoised object each time it is written again, so a stack
of diamonds is refused (`Larger`) rather than doubled. The depth bound is 256, the parser's own bound on a direct nest
(`Deeper`), and it refuses rather than cutting. `fresh_copy` answers each of these as
`FreshCopyError::EncryptionDictionary`.

## Consequences

- A copy is never written with an encryption dictionary that differs from the source's: it is the source's whole, or it
  is refused out loud.
- An `/Encrypt` that legitimately shares a crypt filter dictionary between `/CF` entries is carried, once per place.

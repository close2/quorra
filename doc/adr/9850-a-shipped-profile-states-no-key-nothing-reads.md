# 9850 — A shipped profile states no key nothing reads

Status: accepted, 2026-12-23; the built parts are the profiles, `toml.rs` (`asked`, for tests) and `config.rs`'s
test `no_shipped_profile_states_a_key_the_reader_does_not_read`.
Context: `doc/rfc/0007` section 3, ADRs 1286, 1979, 1990.

## The question

The reader passes over a key it does not know, so that a site may gain one. The shipped profiles had
filled with keys written for mitigations nobody built: `via`, `replacement`, `keep-rejected`,
`prefer`, `on-missing`, `catalogue`, `schemas`, a 3D transcoder, and `on-missing-password` beside a
`discard` that asks for none. An operator reads a profile to learn what can be chosen, and was told of
choices that did nothing.

## Decision

1. **Those keys and the rows made of nothing else are gone** from every shipped profile. No answer
   changes: at the five ICC rows the decision table's own answer stood under every profile already.
   `keep-everything` answers the 3D row `stop`, with the reason, which is what it did.
2. **A test holds them to none.** While tests run, the TOML reader records which key of which table was
   asked for, and every key a shipped profile states is asked for at one target or another.
3. **An operator's own file is not held to it.** A key we do not know may be a typing mistake, and a
   warning there is a mitigation of its own, not built here.

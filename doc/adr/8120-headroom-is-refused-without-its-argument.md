# 8120 — Headroom is refused without its argument

Session 2989. Status: **accepted**. Finding 2482-I07. Context: `crates/gate-ratchet/src/lib.rs`.

## Decision

`ceiling_with_headroom` and `floor_with_headroom` exist so a bound can stand away from its
population with the reason printed beside it on every run. Their contract is that reason. They
accepted a blank one, which loosened the ratchet and printed a trailing dash, and a headroom of zero,
which is the plain `ceiling` or `floor` called by the wrong name.

Both now panic, naming the gate, on a `why` that is empty after trimming and on a headroom of zero.
The size of a non-zero headroom stays the caller's argument: the crate cannot tell a reasoned
distance from a loose one, and printing it beside the reason on every run is how a reader judges it.
Nothing calls either function yet, so the first caller meets the contract rather than the gap.

## Test

`headroom_without_a_reason_is_refused`, `a_headroom_of_none_is_the_plain_bound`.

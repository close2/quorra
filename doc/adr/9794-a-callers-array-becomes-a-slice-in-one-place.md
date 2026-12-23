# 9794 — A caller's array becomes a slice in one place

Status: accepted. Session 3230. Review 3226 finding J14. Code: `crates/viewer-ffi/src/abi/shared.rs`
(`caller_array`) and every entry point that takes an array.

## Context

A C host passes `SIZE_MAX` as a length when `ftell` failed. Building a slice of more than `isize::MAX`
bytes is undefined behaviour in Rust. Four entry points checked first; the others built the slice.

## Decision

`caller_array` is the one place a pointer and a count become a slice. It answers a null pointer with a count
as `QUORRA_NULL_ARGUMENT`, nothing with an empty slice, and a count no object can have as the status each
entry point already used. `unsafe_position.rs` holds that no other line of the interface builds one.

It cannot tell a wrong length from a right one below that bound. No callee can.

## Tests

`crates/viewer-ffi/tests/abi_refuses_impossible_lengths.rs`; its three tests aborted on the former code.

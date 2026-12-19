# 8829 — An ABI count reserves nothing before an element is read

Session 3079. Status: **accepted**, built in `crates/viewer-ffi/src/abi/shared.rs` (`caller_array_fits`) and
`crates/viewer-ffi/src/abi/host.rs` (`quorra_trust_anchors`, `quorra_trusted_lists`, `quorra_reference_files`,
`quorra_audience`). Answers review 2501's I09 for those four entry points. Test: `viewer-ffi`'s
`tests/abi_bounds.rs`.

## Context

The four entry points took `count` arrays from a C caller and called `Vec::with_capacity(count)` before reading one
element. `count = SIZE_MAX` overflowed the capacity and panicked inside `extern "C"`, which aborts the host process; a
count of a million with a null first element reserved 48 MiB for a refusal. Each `lengths[i]` went to
`slice::from_raw_parts` unchecked, while that function, like `pointer::add`, requires the span to fit in `isize::MAX`
bytes.

## Decision

1. A `count` whose array of pointers could not fit in `isize::MAX` bytes names no array. A `lengths[i]` past it is the
   same. Either one is answered `QUORRA_OUT_OF_RANGE` before anything is read or reserved.
2. The vectors grow as elements are read, never reserved on the caller's count. What a caller holds is bounded by what
   it really passed, and an allocation is made only for an element that was read.

The instrument is the test binary's own allocator, which records the largest single request on the calling thread.
Before: 50 331 648 bytes (`quorra_trust_anchors`) and 25 165 824 (`quorra_audience`) for a claimed count of 2^20 with a
null first element, and `SIGABRT` for `SIZE_MAX` and for a `SIZE_MAX` length. After: under 2^20 bytes, and
`QUORRA_OUT_OF_RANGE`.

## Not done

The finding's other sites: nine `from_raw_parts` constructions elsewhere in the ABI (`commands.rs`, `edits.rs`,
`event_stream.rs`, `window_calls.rs`, and `quorra_recipient_key`, `quorra_respond`, `quorra_policy_copy` and
`quorra_revocation_material` in `host.rs`), and a length cap on text parameters. Their shape is the one helper used here,
and they are left for the G5 group.

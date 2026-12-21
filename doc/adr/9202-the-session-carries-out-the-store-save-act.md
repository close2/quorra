# 9202 — The session carries out the store save act

Session 3125. Status: **accepted, built** (`viewer-ffi`'s `abi/edits.rs`: `quorra_save_revocation`;
`session/editing.rs`: `Session::save_revocation`; `include/quorra.h`; the Windows interop's
`Native.Commands.cs`). Review 2470's V07. Context: ADRs 4201, 4215, 4216.

## The question

`QUORRA_ACT_SAVE_REVOCATION` (27) is in the list `quorra_key_press` returns, and a `quorra_viewer`
caller can fetch with `quorra_revocation_locations` and hand material in with
`quorra_revocation_material`, but no function sent `Command::SaveRevocation`; only `quorra_window`
reached it. The header also said the material is "never written into" the document, which the act
contradicts. Give the act a function, or retire it?

## The decision

**A function.** ADR 4216 makes the store save a reader's act in every window, and a host that drives
a session is a window too; retiring the act would leave such a host a key it cannot carry out.
`quorra_save_revocation(viewer, events)` sends the core's command and answers as `quorra_save` does,
with the bytes on a `QUORRA_EVENT_SAVED`. Acts 25 to 27 now say what the caller does for each, and
`quorra_revocation_material`'s sentence says the material is written in only by the new function.

## What it costs

One entry point (the counts in `unsafe_position.rs` and `header_and_library_agree.rs` move by one)
and its line in the Windows interop. Test: `tests/save_revocation.rs`.

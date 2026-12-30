# 11328 — `zbus` 5 is patched, and its exception goes

Status: accepted, 2026-12-29. Retires ADR 10670's ignore. Context: ADR 2038 (the three unmaintained crates of the same route), ADR 0214 (the
adapter). Code: `Cargo.lock`, `deny.toml`, `doc/stack.md`'s accessibility row. Cites no clause of ISO 32000-2 and moves no ledger row.

## Context

CI's `deny` job fails on RUSTSEC-2026-0740 for `zbus` 5.18.0 and on its companion for `zvariant` 5.13.1: one message on the session bus can end this
program's accessibility connection, make it panic, or take up to 3 GiB. ADR 10670 accepted an earlier fault of the same kind because no 5.x was
patched. One is now.

## Decision

`zbus` goes to 5.19.2 and `zvariant` to 5.15.2, inside the range `accesskit_unix` 0.22.1 asks for, so no other crate moves. `cargo deny`
then reports the ignored RUSTSEC-2026-0724 as not encountered, so its line and its argument leave `deny.toml`. The three notices of ADR 2038
stay: the crates are still called unmaintained, though they did receive this release.

It adds one small crate, `zcheapstr`, by the same authors and under the same licence rule; `cargo deny` passes it.

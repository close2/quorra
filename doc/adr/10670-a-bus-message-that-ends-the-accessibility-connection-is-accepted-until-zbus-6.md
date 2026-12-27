# 10670 — A bus message that ends the accessibility connection is accepted until `zbus` 6

Status: accepted, 2026-12-27. Context: ADR 2038 (the three unmaintained crates of the same route), ADR 0214 (the adapter). Code: `deny.toml`,
`doc/stack.md`'s accessibility row. Cites no clause of ISO 32000-2 and moves no ledger row.

## Context

CI's `deny` job fails on RUSTSEC-2026-0724, published on 2026-12-26: `zbus` before 6.9.0 stops reading its connection at a message whose header
holds a field it does not know, where the D-Bus specification says to ignore such a field. The bus has to pass the field on, which dbus-broker and
dbus-daemon before 1.13 do. The advisory rates the effect as availability alone.

This program holds `zbus` 5.18.0 through `accesskit_unix` 0.22.1 and nothing else. No 5.x is patched. Read on crates.io on 2026-12-27, the newest
`accesskit_unix`, 0.24.2, asks `zbus ^5.19` and `atspi ^0.29`, so no bump clears it.

## Decision

The advisory is ignored by its identifier, with its reason beside it. It is a vulnerability, where ADR 2038's three are notices, so that ADR's
argument does not carry it and this one is its own.

What it costs: another program of the same user can end this program's accessibility until it is started again, and nothing says so on the screen.
A document cannot send the message, nothing is read or written by it, and the window goes on working. A program of the same user can already do
worse to this one than close its accessibility.

`unmaintained = "all"` is written out in the same table. `cargo deny` 0.22, which CI runs, looks for unmaintained crates among the workspace's own
dependencies only unless it is told otherwise, so it called every line for a transitive one `advisory-not-detected` while the crates were still
linked. That warning is the signal ADR 2038 §4 waits for, and it was false. With the key both versions, 0.20.2 and 0.22.2, answer alike.

## Not taken

- **No accessibility on Linux until `zbus` 6.** It is the loss the flaw can cause, made certain and for everybody.
- **The mend carried onto a fork of `zbus` 5.** It is a fork of a crate that is replaced by its own next version, to keep from one peer of the same
  user what that peer can have by other means.

## Revisit

With the first `accesskit_unix` on `zbus` 6, which clears this line and the three of ADR 2038 together.

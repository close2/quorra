# 3500 — A bus library with its faults mended

2026-12-29, `pdf-viewer-assemble`, branch `zbus-advisory`, on `1c0704e01`. CI's `deny` job was red on two advisories published for the library that
carries accessibility on Linux.

- **The mend.** `zbus` 5.18.0 to 5.19.2 and `zvariant` 5.13.1 to 5.15.2 in `Cargo.lock` ([ADR 11328](../adr/11328-zbus-5-is-patched-and-its-exception-goes.md)).
- **What went.** The ignore of RUSTSEC-2026-0724, which the same release mends.

**Gates.** `cargo deny check` and the tests of `viewer-accessibility`, exit 0 each. No other test and no walk ran.

# 3550 — The bus library's next fault mended

2027-01-01, `pdf-viewer-lane7`, branch `zbus-5-19-3`, on `30c59ff3d`. CI's `deny` job was red on an advisory published for the library that carries accessibility on Linux,
RUSTSEC-2026-0752: a service whose method takes an object in or out while its properties are read can wait for itself for ever.

- **The mend.** `zbus` and `zbus_macros` 5.19.2 to 5.19.3 in `Cargo.lock`, and nothing else there ([ADR 11328](../adr/11328-zbus-5-is-patched-and-its-exception-goes.md)).

**Gates.** `cargo deny check` and the tests of `viewer-accessibility`, exit 0 each. No other test and no walk ran.

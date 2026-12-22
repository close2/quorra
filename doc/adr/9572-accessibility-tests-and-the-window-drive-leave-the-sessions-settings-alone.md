# 9572 — Accessibility tests read no session flag, and the window drive writes no settings

Session 3180. Status: **accepted**, built in `crates/viewer-gtk/src/confined/speaking.rs` and `tools/drive-windows.sh`.

## Context

A test of the confined tab's spoken tree passed or failed by the account it ran in. `org.a11y.Status IsEnabled` says
whether an assistive technology is attached, the tab builds its tree only then, and the test asked the session. The flag
was on because the window drive had turned it on: on a private bus the accessibility service still stores the value in
the account's own `dconf`, where every later session reads it.

## Decision

- **The test states whether somebody listens.** Under test the window reads its own switch and never the bus. The suites
  of `viewer-gtk`, `viewer-qt` and `viewer-accessibility` were run on a bus that says `true` and on one that says
  `false`, with the same result.
- **The drive runs with `GSETTINGS_BACKEND=memory`**, so what it turns on ends with the drive.

An account where an earlier drive stored the key keeps it until a person resets it.

# 9219 — Every binary root forbids `unsafe`

Session 3127. Status: **accepted, built** (`#![forbid(unsafe_code)]` in `quorra-transform`'s
`quorra-transform.rs` and `viewer-ui`'s `quorra.rs` and `quorra-confined.rs`;
`tools/conformance/tests/binary_roots.rs`). Review 2307's S11. Context: `CLAUDE.md` principle 3.

## The question

A binary is a crate of its own, so a package's `lib.rs` attribute does not reach `src/main.rs` or
`src/bin/*.rs`. Three program roots that read documents — `quorra-transform`, which parses in its
own process under `--in-process`, and `quorra` and `quorra-confined` — forbade nothing, and the
workspace sets no `unsafe_code` lint. A bare `unsafe {}` block in any of them compiled and passed
every gate. Add the attribute, or the workspace lint?

## The decision

**The attribute on each root, and a gate that finds the next one.** A workspace `forbid` would have
to be left by the crates that bind C and C++ (`viewer-qt`, `inherited-descriptors`, the platform
hosts), each then setting its own lint table, which moves the exception from a named list into
every manifest. The conformance test reads every `src/main.rs` and `src/bin/*.rs` under `crates/`
and requires the attribute on its own line, with one root named beside the rule it answers to:
`quorra-qt`, which writes `deny` and lifts it only where `viewer-qt`'s `unsafe_position.rs` allows.

## Consequences

- `tools/` binaries read the repository, not documents, and are not swept.

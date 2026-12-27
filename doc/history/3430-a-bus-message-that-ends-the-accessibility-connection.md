# 3430 — A bus message that ends the accessibility connection

2026-12-27, a small round over `566bab1e1`, for the red `deny` job of CI run 52119127362. ADR 10670. No question.

- **RUSTSEC-2026-0724 is ignored by name.** It was published the day before. It reaches `zbus` 5.18.0 through `accesskit_unix`, no `zbus` 5 is
  patched, and the newest `accesskit_unix` still asks for `zbus` 5.
- **The lines that "matched nothing" matched.** CI's `cargo deny` 0.22.2 judges only the workspace's own dependencies as unmaintained by default;
  this machine's 0.20.2 judges all. `unmaintained = "all"` makes both say the same.

**Gates.** `cargo deny --all-features check`, the workflow's command, exit 0 under 0.20.2 and under 0.22.2: advisories, bans, licenses and sources
ok, and no `advisory-not-detected`. `cargo test -p conformance --no-fail-fast`: 604 passed and 1 failed, which was this paragraph's own missing
counts; `--test records` after it: 3 passed, exit 0. No code changed, so no other gate ran.

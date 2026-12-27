# 3439 — A Windows worker starts again

2026-12-27, the orchestrator. Main could start no worker in an `AppContainer` on Windows from `31c728fa5` on: CI run 52155219261, the first
one to run that change there, failed with `ERROR_ENVVAR_NOT_FOUND` at every such start, so there was no confined print, decoder or
script worker. Round 3435 found the cause while it mended something else; this takes its mend alone, so that main does not wait for the rest.

**What changed.** `windows_sandbox`'s `worker_environment` gives a worker that starts in a container the starter's `LOCALAPPDATA` beside
`SystemRoot` and `WINDIR`. ADR 10690 says why and what it costs; ADR 10614 is amended.

**How it could land broken.** ADR 10614 was judged by reading and by Linux and cross-compiled checks, and nothing ran on Windows before the
push. Its draft said so.

**Gates.** `cargo clippy --target x86_64-pc-windows-gnu -- -D warnings` on `windows-sandbox` (all targets) exit 0 and on `pdf-sandbox` exit 0.
`cargo test -p conformance --no-fail-fast`: 605 passed, 1 failed, the one being this paragraph, which had no figures yet; `--test records`
exit 0 after it. On Windows: a CI run of this branch, started by hand before main took it; the tests red in run 52155219261 are what it judges.

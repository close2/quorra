# 3432 — Two CI jobs reach their ceiling and judge nothing

2026-12-27, a small round over `020d1b2c2`, for `miri (pdf-syntax)` and `build (Windows)`. No ADR and no question.

- **`miri (pdf-syntax)` ran one test far past its ceiling.** It last ended by itself in run 51724008309 (2026-12-25, 13.4 minutes, 200
  tests). From the next run it was cancelled at 50 minutes, the log's last test line being `an_object_is_read_within_its_own_bytes`; the next
  by name, `objects_that_run_to_one_end_cost_the_file_once`, was new and reads 20 000 headers in each of four files. Under `cfg!(miri)` it now
  has 200. The last assertion keeps its force there: with the pass's bound lifted, 200 headers read 401 340 bytes of an 8 088-byte file, and it
  fails.
- **`build (Windows)`'s two cancellations of 2026-12-27 have two causes, neither of them in the ceiling.** In run 52097909998 the checkout took
  30 minutes, 29 of them between starting to clone `doc/corpora/format-corpus` and starting the next submodule; it took 47 to 73 seconds in the
  other runs read. In run 52119127362 every step ran at about 1.5 times run 52091308029's (lint 581 s against 345 s, the executables 747 s
  against 485 s). The job had no Rust cache to restore in the five runs of 2026-12-24 to 27 whose logs were
  searched, a green one among them: the repository's caches stood at 10.2 to 10.4 GB against GitHub's 10 GB, with no Windows `platforms` entry,
  and a failed or cancelled job saves none. Green runs that restored it (51192047639, 51069681404) took 17 and 21 minutes, a cold green one
  31. The ceiling stays.
- **The same job also failed a test, mended on `main` while this round ran** (`3de00a555`): a confined save of a document on disk is
  `Event::Saved` on Windows, where no descriptor crosses (ADR 10158, item 2). It failed in runs 52119127362 and 52132105235, and a failed job
  saves no cache.
- **Jobs within a fifth of their ceiling, unchanged.** `print-windows` (45): 40.8 and 42.0 minutes. `test` (90): 84.8 in run 51069681404 and a
  cancellation at 90.3 in run 51468618332; 44.3 today. `miri (pdf-render)` (75): 66.4, and three cancellations on 2026-12-24; 19.5 to 31.1
  since.

**Gates.** `cargo +nightly miri test -p pdf-syntax --lib`, in two parts under a load above 100: every one of the 205 tests ran, 191 passed,
14 were ignored, none failed (the second part's line: 130 passed, 6 ignored, 69 filtered out, exit 0). Natively `cargo test -p pdf-syntax --lib`
205 passed; `cargo clippy --all-targets -- -D warnings` on `pdf-syntax` exit 0 for Linux and for `x86_64-pc-windows-gnu`; `cargo fmt --check`
exit 0. Only test code changed, so no corpus gate ran.
`cargo test -p conformance --no-fail-fast`: 604 passed, 1 failed, the teaching stamp of `how-a-page-lands-on-the-screen.md` Stage 1, which
rests on `crates/pdf-syntax/src/document`. The stage was read again (it says nothing the test constant changes) and stamped; `--test teaching`
then 7 passed and `--test records` 3 passed, both exit 0. The whole of it again on the tree
brought to `3de00a555`: 606 passed, 0 failed, exit 0.

# 2941 — A ledger test found as a test, a bound against its base, and every worker shipped

2026-12-15, `pdf-viewer-lane6`, branch `round-2941` on `main` `5b3e8deb3`. ADRs 7733 to 7737; ADRs
7738 to 7740 and Q2442 are unused. Audit queue Q032 (non-clock half) and Q033.

- **2346-Q08** (ADR 7733): `missing_site` finds a ledger row's test through `read_functions`, as a
  definition outside a comment that carries `#[test]` or a harness's `#[…::test]`. A program's
  function is a census. The 35 `#[gtk4::test]` sites pass. `classify` says `missing` for a plain
  function in a test file. Planted in `a_test_site_is_found_as_a_test_and_not_as_text`.
- **2346-Q09** (ADR 7734): `ratchets.rs` compares every named integer bound in a changed Rust file
  with its value at the merge base with `main` (`HEAD^` on `main` or a PR merge). A ceiling that
  rose or a floor that fell must cite a new ADR above it. It was planted live
  (`UNNAMED_SECTION_CEILING` 46 → 47 was named), and CI's `test` job checks out at `fetch-depth: 2`.
- **2364-D04** (ADR 7735): `install_featured` builds with `-p <package>`. `worker_features.rs`
  holds both ship builds and prints what a workspace build would add to the script worker: the
  `smallvec` `union` feature, `rustix` `mm`/`shm`, and more.
- **2364-D05** (ADR 7735): every snapshot target ships `quorra-draw`, `pdf-media-worker`,
  `pdf-script-worker` and `quorra-sound`. CI builds the two decoding workers alone and the two
  featured programs from their own package. A test holds each target's `bins` to `batch.sh`'s
  install lists, less named exceptions. `snapshot.yml`'s release text names them. `platform-check.sh` adds `quorra-draw` to
  macOS's selection and checks the two featured programs with their feature (`--featured`), and
  the audit admits a feature-gated binary only where such a run names its features; all four were
  cross-checked here for macOS and Windows.
- **2364-D08** (ADR 7736): every `uses:` pinned to a commit, its release in a comment; `ci.yml` is
  `contents: read`; a `dependency` round moves the pins. Held by the new `ci_actions.rs`.
- **2364-D09** (ADR 7737): `qt_page` sends an image that fails `is_consistent` as no picture.
  `window.cpp`'s `rgbaFits` (dimensions and stride within `int`, and the buffer at least
  `w*h*4`) guards the preview, thumbnail, print and frame `QImage`s, and refuses by name on stderr.
- **2365-B04**: `doc/crate-map.md` rows for `pdf-media-worker` and `quorra-sound`, held by the new
  `tools/conformance/tests/crate_map.rs` (members by name or directory, plus `kio/` and
  `hosts/windows/`).
- **Left**: 2364-D07, which needs a `dotnet restore` on Windows and the runtime's licence read, not
  an owner decision. A `gate-ratchet` doc edit was reverted, since it owes four heavy reverse
  dependencies' gates. Ledger rows are unchanged, as no clause is touched.

**Gates.** `final.sh` (`-p` conformance, gate-ratchet, viewer-qt, pdf-retrieve, spec-errata; no fuzz, as no public
type changed): fmt 0, clippy 0, bins 0, windows 0, nextest 100 (717 run, 715 passed; audit-diff: 2 failed, 0
expected), doc 0, conf 100. The two: this paragraph's placeholder, and `platform_checks` pinning the audit's
"six calibrated omissions", now seven; the string was corrected. A first run lost nextest's build to the shared
sccache server's exit. This paragraph written, conformance rerun on the final source: conf 0.

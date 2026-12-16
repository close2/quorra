# 2834 — The release archives carry every crate's notice, and a pipeline compile no longer holds the store's lock

2026-12-12, `pdf-viewer-lane7`, branch `round-2834` (`main` after 2828), the audit queue. ADRs
6877, 6878 and 6879. ADRs 6880 to 6884 and Q2335 are unused.

- **2364-D06** (ADRs 6877, 6878). `tools/third-party-notices.py` writes `THIRD-PARTY-NOTICES` from
  `Cargo.lock`. Its roots are the binaries `ci.yml`'s snapshot matrix ships for a target, plus the
  libraries the archive ships, among them `viewer_ffi.dll` for the WinUI folder. It takes the
  normal-edge closure under `cargo metadata --filter-platform` and prints each package's licence
  files verbatim, each identical text once. A licence expression that `deny.toml`'s `allow` and
  exceptions do not admit is refused. CI's Package step writes the file beside `NOTICE`, the WinUI
  folder copies it, and `NOTICE`'s preamble points at it. Packages published without a licence file
  are served from their repositories' root files at a named commit, kept under
  `data/third-party-notices/` with `index.toml` and `PROVENANCE.md`. Examples are accesskit, objc2,
  rusty_h264, spirv, profiling, enough, dasp_sample and clipboard-win. `dispatch` and `ipp` have no
  text anywhere, so their entries print the declared licence and authors and say so.
  `tools/conformance/tests/third_party_notices.rs` checks every matrix target, refuses an index
  entry no archive ships, plants a hidden tiny-skia file that must be refused by name, and holds the
  library table and the packaging lines to `ci.yml`. The stale-entry check caught ten wrong index
  entries on its first run.
- **2327-H05** (ADR 6879). `PipelineStore` keeps one `OnceLock` slot per `(Kind, format)`, in a
  table locked only to find a slot, and layouts and modules each get a `OnceLock`. The generated
  shaders' maps sit under a lock of their own. A frame needing a built pipeline, another pipeline,
  or a layout waits for no warm-up compile, and a second ask for the same pipeline waits in its
  slot. Two tests use a compile-stall hook. With the old lock planted back, the first fails by
  patience. `get` now names a wait in a slot as a compile, as `compute_lane` does.
- **Clock**: ABBA of a fresh device's first frame on RADV, `walk.lock`, load 22 to 33. Warm cache:
  26.3 and 24.8 ms before, 26.8 and 28.4 after. Cold cache: 158.5 and 129.1 before, 75.1 and 166.0
  after. Unsettled. Bring-up cannot move (`PipelineStore::new` is the same).
- **Launch miss, probably this change's**: PDF20_AN001-BPC `peak_anon_mib` 6.578 against a band of
  4.0 to 6.5. Over the lock-free compiles: after 6.578 and 6.215, before 5.875 and 5.758; a fourth
  run was cut by its time limit. Compiles now overlap in the driver, so their allocations do too.
- **Left**: that miss, before this merges; `quorra --licences`; the generated maps' slots;
  `raster/doc/answer-nonblocking-render.md`'s sentence on the one lock (a reply on record).

**Gates.** On the final source (stamp `d32166efc44cb4dd`): fmt 0, clippy 0, bins 0, windows 0,
doc 0, fuzz 0, notices 0. nextest 100: 2076 of 2077 passed, the one failure
`conformance::records::every_record_since_the_rule_states_its_gates` on this record's unfilled Gates
line, which passes after this paragraph. conf 100 for the same test. launch_path 101 on the one
`peak_anon_mib` miss above. `expected-failures-current.json` is empty and stays so.

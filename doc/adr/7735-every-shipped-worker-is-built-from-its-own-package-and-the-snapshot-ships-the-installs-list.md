# 7735 — Every shipped worker is built from its own package, and the snapshot ships the install's list

Session 2941. Status: **accepted**. Answers 2364-D04 and 2364-D05. Context: ADRs 1616, 1714, 2138,
3297, 3317, 2374.

## D04: the featured programs

`tools/batch.sh`'s `install_featured` built the script worker and the sound helper with `cargo build
--release --bin <name> --features <pkg>/<feature>` and no `-p`. That selects every member, so the
process that runs a document's scripts was built with every feature the windows' graph turns on.
`worker_features.rs` now prints the census of what that run adds: among others, `smallvec`'s
`union`, `rustix`'s `mm`, `pipe` and `shm`, and `bytemuck`'s `extern_crate_alloc`. Each featured
program is now built with `-p` and the package its feature names, which is ADR 1616's own line.
`the_featured_programs_and_the_media_worker_are_built_from_their_own_package` holds both builds
that ship them, `tools/batch.sh` and CI, and holds their `alone` and `featured` lists equal. It also
holds that the media worker, which decodes a document's sounds and clips, is in `install_alone`.

## D05: the snapshot

CI's per-target `bins` lists and `batch.sh`'s install lists were two lists that nothing held
together. The snapshot came to ship none of `pdf-script-worker`, `pdf-media-worker`, `quorra-sound`
or `quorra-draw`, so a published window could only say that its helper was not found. All four are
now in every target's list. `tools/platform-check-audit.py` requires every shipped non-Linux
program to be in `platform-check.sh`'s selection for its target, which CI's `build (macOS)` and
`build (Windows)` jobs lint. So `quorra-draw` joins macOS's selection. A program behind
`required-features` was refused outright, so the two featured programs are now checked in runs of
their own package with their feature (`platform-check.sh`'s `featured`, listed by `--featured`). The
audit admits a feature-gated binary only where such a run names each of its features, and a seventh
calibration plants a missing one. Before the edit, `cargo check --target aarch64-apple-darwin` and
`--target x86_64-pc-windows-gnu` were run here over the four programs' bins. CI's build step builds the two decoding workers
alone and the two featured programs from their own package, with `batch.sh`'s two lists spelled the
same way. `every_snapshot_target_ships_what_the_install_builds_less_its_named_exceptions` holds
each target's list equal to the install's, less a named set: Windows' own print and
Projected-File-System programs off Windows, the toolkit hosts and the FUSE mount off Linux, and the
transform worker on Windows.

## Cost

Four more release links per snapshot leg. The first macOS and Windows snapshot links of the four are
made by the post-merge run; a target that cannot link one is a finding against that target's
exception list, argued there.

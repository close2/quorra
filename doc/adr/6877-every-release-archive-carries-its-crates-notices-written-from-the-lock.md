# 6877 — Every release archive carries its crates' notices, written from the lock

Session 2834. Status: **accepted**. Context: review 2364 finding D06; ADR 0819 (the Apache-2.0
relicensing); ADR 1152 (the snapshot's packaging); `deny.toml`'s `[licenses]`; ADR 6878 (the
packages whose source holds no licence file).

## Context

The snapshot archives carried `LICENSE` and `NOTICE`, and `NOTICE` covers data and said it was not a
crate list. Every shipped binary statically links crates under BSD-2-Clause and BSD-3-Clause, whose
condition 2 obliges a binary distribution to reproduce the copyright notice, conditions and
disclaimer, and under MIT and ISC, whose permission notice is to be included in all copies.
tiny-skia, mozjpeg-rs (with its Independent JPEG Group sentence), the dalek crates and rusty_h264
are among them. `cargo deny check licenses` checks that a licence is permitted. Nothing produced
the notices.

## Decision

**A file `THIRD-PARTY-NOTICES` beside `NOTICE` in every archive, written at packaging time by
`tools/third-party-notices.py` from `Cargo.lock`.**

- The roots are the binaries in `ci.yml`'s snapshot matrix for the target, which is the one line
  that decides what an archive holds, plus the libraries the archive ships, in a table the
  conformance test holds to a `cargo build` in `ci.yml`. The Windows notices also carry
  `viewer_ffi.dll`'s graph, because the WinUI folder copies the Windows archive's file.
- The packages are the closure over `cargo metadata --filter-platform <target>`, following normal
  dependency edges only. Procedural macros are kept, which errs towards too many.
- Each package's notice is its source root's licence, copying, copyright and notice files, verbatim.
  An identical text is printed once and referred to after that.
- deny.toml is the cross-check: a licence expression that names nothing `allow` or a per-crate
  exception admits is refused, as `cargo deny` refuses it.

A Python script rather than `cargo-about`: `doc/stack.md` admits no build-time tool for this, the
script is short, and it reads the same lock the build reads. `quorra --licences` does not print the
file yet: it is about 0.8 MB, a compiled-in copy is a second artefact to keep in step, and the review's
fix group names it as its own step.

## The check

`tools/conformance/tests/third_party_notices.rs` runs `--check` over every matrix target, and the
script exits 1, naming each package, where a shipped package has no notice. The refusal is
calibrated by planting: tiny-skia's file is hidden with `--without-licence-of`, and the test asserts
that the run fails and names it. The same test asserts that the Package step writes the file and the
WinUI folder copies it. The Package step itself fails when the script refuses, so an archive is not
published without the file.

## Cost

About 0.8 MB of text in each archive, and a `cargo metadata` run in each Package step. A package
added to the graph with no licence file fails the conformance test until ADR 6878's index serves it.

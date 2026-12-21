# 9254 — The instruments stay in `examples/`, and the two teaching examples are named

Session 3132. Status: **accepted, built** (`crates/pdf-model/examples/README.md`; the first doc
line of `render_at.rs` and `readback.rs`). Answers review 2312 finding A12. Context: `CLAUDE.md`
principle 4; ADR 1023 (a record keeps its chronology); `tools/conformance/tests/commands.rs`.

## The question

A student looking for a program to run in `crates/pdf-model/examples/` finds mostly instruments:
corpus censuses, cost and price probes, callgrind drivers. The two programs the teaching walks run,
`render_at` and `readback`, were not distinguished from them. Should the instruments move where a
student will not take them for examples?

## The decision

**They stay, and the directory says which two are examples.** `examples/README.md` — the page a
code host shows on opening the directory — names `render_at` and `readback` as the programs to
start with, each with what it shows and the command that runs it, and says that everything else is
an instrument and how its name says so. Each of the two opens its doc comment with "A teaching
example:", so the distinction survives being read without the README.

## Why not move them

- **Cargo runs a non-product program as an example.** It discovers `examples/*.rs` and
  `examples/*/main.rs` and nothing else, so a directory of instruments would need either one
  `[[example]]` table per instrument in `pdf-model`'s manifest — a manifest a student reads first,
  made mostly of plumbing — or a new workspace crate whose only content is binaries, which the
  conformance sweeps, the Windows lint and every gate's `-p` set would then carry.
- **The commands that cite them must keep working.** `cargo run -p pdf-model --example <name>`
  is the spelling in each instrument's own doc comment, in the tools that drive them
  (`tools/gwg-render.sh`, `tools/slow-release.sh`), in the TODO and habit documents, and in records
  under `doc/history/` and `doc/adr/`, which ADR 1023 forbids rewriting. A `[[example]]` table
  keeps the spelling, but a crate move does not, and the records would then cite commands that no
  longer run. `grep -rlE "\-p pdf-model (--release )?--example" doc tools crates` counts the files.
- **What the finding asks for is legibility, and the README gives it at no cost to either.** The
  student finds the two programs first; the measurer keeps the command they read in a record.

## What is not done here

`render-raster/examples/` and `viewer-core/examples/` are instruments too, and `raster` has no
example; the finding's proposal of a short `raster` example that the page walk runs is a change to
a teaching walk, left for the round that owns that walk.

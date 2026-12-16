# 6878 — A package published without its licence file is served from its repository

Session 2834. Status: **accepted**. Context: ADR 6877; `data/third-party-notices/PROVENANCE.md`.

## Context

The first run of ADR 6877's check refused packages on every target whose crates.io source holds a
`license` field and no licence file. Examples are accesskit's four crates, the objc2 family on macOS,
rusty_h264's two BSD-2-Clause crates, `spirv`, `profiling`, `enough` and `dasp_sample`. Their
licence files are at their repositories' roots, outside the published crate.

## Decision

**The repository's own licence files, fetched once at a named commit, kept byte for byte under
`data/third-party-notices/<owner>-<repo>/`, and mapped to packages by name in `index.toml`.** The
notices print each file with the repository and commit it came from. The default branch's commit
rather than a version tag: only some of these repositories tag crate releases, and a licence file
belongs to a repository, not to a crate version. A file without an extension gets `.txt`, which
`tools/batch.sh`'s untracked-file check admits.

**Two packages have no text anywhere**: `dispatch` (macOS, `MIT`) and `ipp` (`MIT/Apache-2.0`).
Neither their published source nor any path in their repositories holds a licence file. They are
`unwritten` entries: the notice prints the declared licence and the manifest's authors, and says
that no text exists. This is a choice. Inventing a copyright line for another person's code would be
a false statement in a legal notice, and leaving the package out would hide that it is shipped.

`--check` over every matrix target also refuses an index entry that no archive ships, so the index
cannot outlive its packages. That check caught `error-code`, which carries its own file, and nine
objc2 crates no archive links, on its first run.

## Reopening

When an `unwritten` package's repository gains a licence file, its entry becomes an `upstream` one.
When a served package starts publishing its file, the stale-entry check does not see it, because the
package is still shipped. The package's own file then takes precedence, since the script reads the
source first, and the index entry becomes dead weight for a later tidy.

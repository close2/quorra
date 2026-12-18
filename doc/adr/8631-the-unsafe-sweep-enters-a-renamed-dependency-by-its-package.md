# 8631 — The unsafe sweep enters a renamed dependency by its package, and says a key it cannot place

Session 3053. Status: **accepted**. Finding 2474-G08. Context: `CLAUDE.md` principle 3; `doc/questions/A1129`; ADR 4260; `tools/conformance/tests/unsafe_dependencies.rs`.

## What was wrong

`normal_dependency_names` returned a member manifest's dependency *keys*, and the closure kept the lock entries whose name equals one. Cargo's rename (`alias = { package = "real" }`) keys a dependency by its alias while the lock lists `real`, so the package and everything under it would be skipped with no `unresolved` line. No member renames a dependency today; the hole was latent.

## Decision

- The manifest reading returns packages: `package = "…"` in an inline table, as a dotted `alias.package` field, or inside a `[dependencies.alias]` table replaces the key.
- Every name the reading returns must be one the lock lists for the member; one that is not becomes an `unresolved` line. That catches what the manifest alone cannot show — a rename made in the workspace's own `[workspace.dependencies]`, which a member inherits with `alias.workspace = true` — instead of skipping it in silence. The real tree passes the new check.

## Tests

`a_renamed_dependency_is_entered_by_its_package`: a planted lock with `real` and its dependency `beneath`, the member naming it as `alias` in each of the three spellings, reaches both; a member inheriting `alias.workspace = true` is reported unresolved. Fails on the old reading (neither `real` nor `beneath` reached; no unresolved line).

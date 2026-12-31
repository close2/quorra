# 11458 — A fuzz target named alone is a target

Status: accepted. Session 3522.
Code: `fuzz/seeds.sh`; `a_target_named_alone_is_seeded_into_the_default_root` in `tools/conformance/tests/fuzz_seeds.rs`.

## The fault

`fuzz/seeds.sh page` took `page` for the root directory. It then seeded every target, each a census over the whole population, into a new
directory `page` where it was run. `fuzz/seeds.sh check page` takes the same word for a target.

## Decision

A first word that is the name of a target in `fuzz/Cargo.toml` is that target, and the root is `fuzz/corpus`. Any other first word is the
root, as before, so every command written down keeps its meaning. A root that has a target's name is written `./page`.

## Rejected

- **An option for the root.** Every command in the documents and the records names the root first.
- **Refusing the word.** What is meant is plain.

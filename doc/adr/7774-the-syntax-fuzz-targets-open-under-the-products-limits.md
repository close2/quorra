# 7774 — The syntax fuzz targets open under the product's limits

Session 2946. Status: **accepted**. Answers 2366-Z05. Context: `CLAUDE.md` principle 3,
`pdf_syntax::Limits::DEFAULT`, `viewer-core`'s `opening.rs`, `doc/verify.md`'s fuzz section.

## The finding

`document`, `object`, `crypt`, `serialize` and `linearize` lowered every `Limits` field — depth 32
against 256, a dictionary of 256 entries against 65 536, a stream of 1 or 4 MiB against 1 GiB —
while every window opens with `Limits::DEFAULT`. The nesting, the sizes and the repair scans
between the two were never fuzzed.

## Decision

**All five open with `Limits::DEFAULT`; none keeps a tighter bound.** The tight limits bought speed
on short inputs, but what they fuzzed is not what ships, and libFuzzer's own `-timeout` and
`-rss_limit_mb` already bound an execution. The invocations in `doc/verify.md` raise the RSS bound to
4 GiB, the confined worker's ceiling, because one stream decoded at the product's 1 GiB bound costs
about twice that (the reasoning beside `Limits::DEFAULT`); a run that crosses it is a finding about
the product's budget, not about the harness.

`tools/conformance/tests/fuzz_workspace.rs`'s `every_fuzz_target_opens_under_the_products_limits`
fails on any target that imports `pdf_syntax::Limits` and writes a `Limits {` literal, with a
planted pair beside it. A future target that wants a tighter bound argues it in an ADR and changes
the sweep, rather than writing one.

## Cost

Slower executions on inputs that nest deeply or state large collections, which is the population
the finding is about.

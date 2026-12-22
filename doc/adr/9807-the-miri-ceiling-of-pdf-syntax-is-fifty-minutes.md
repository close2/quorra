# 9807 — The Miri ceiling of `pdf-syntax` is fifty minutes

Status: accepted. Session 3232. The owner's `doc/questions/A2636`. Amends ADR 6061's consequence.

ADR 6061 keeps a Miri job's ceiling at about twice a healthy run, so that a job reaching it has hung or
doubled. The `pdf-syntax` job took 22 min 7 s in CI's run 50746998902, and ADR 9230 then put `filter.rs`'s
ten deflate tests back under the interpreter, about 2 min 39 s more: about 24¾ minutes against a ceiling of 30.
`.github/workflows/ci.yml` now gives it 50, which is the rule again.

The cost is a hang seen twenty minutes later on an advisory job. What does not change is ADR 6061's
decision: a test whose subject is a count bound declines the interpreter by itself, and the ceiling is not
raised to hold one. ADR 9519 treated the other job, `pdf-render`, whose ceiling is unchanged at 75.

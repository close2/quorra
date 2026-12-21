# Q2636 — May `miri (pdf-syntax)`'s ceiling rise from 30 to 50 minutes?

Source: round 3136; round 3129's record (`doc/history/3129-the-deflate-tests-run-under-miri-on-inputs-sized-for-the-interpreter.md`);
ADRs 2024, 6061, 9230; `.github/workflows/ci.yml`'s `miri` job.
Status: **open** — answered when `A2636-may-the-miri-pdf-syntax-ceiling-rise-to-fifty-minutes.md` exists beside this file.

## What the round found

ADR 6061 keeps each Miri job's ceiling at about twice a healthy run, so that a job reaching it has hung or
doubled. `miri (pdf-syntax)`'s ceiling is 30 minutes. CI's last green run on `main` (50746998902) took
**22 min 7 s** for that job, already past half the ceiling, with `filter.rs`'s ten deflate tests still ignored.
Round 3129 put the ten back under the interpreter on inputs sized for it (ADR 9230); they add 173.9 s of Miri's
clock, about 2 min 39 s at CI's rate, so the job is expected at about **24¾ minutes of its 30**. Nothing has
hung: the job grew with the tests the crate gained. The rule and the ceiling disagree, and the rule says the
ceiling is the thing to choose, which is the owner's.

## What the tree does meanwhile

Nothing changes: `ci.yml` keeps 30 minutes, and the job is `continue-on-error: true`, so a cancellation is
advisory. No round raises the ceiling without the answer.

## The ask

Which of these keeps ADR 6061's rule?

1. **Raise the ceiling to 50 minutes** (recommended). About twice the expected 24¾, which is the rule as
   written; one line of `ci.yml` and ADR 6061's consequence amended. Cost: a hang is seen 20 minutes later
   on an advisory job, and every addition to the crate's tests moves the next re-reading of the ceiling
   closer, as now.
2. **Split the crate's Miri set across two jobs**, for example `filter::` in one and the rest in the other.
   Each job's ceiling falls to about twice its half. Cost: a second build of about two minutes, and a
   partition written in the workflow by test path, which is the name-filter ADR 0450 removed (`--skip flate`
   took a third test with it and missed the next dependency); a test that falls in neither half is unrun and
   nothing says so, unless the split is by module with a check that the halves cover the crate.
3. **Trim further under `cfg(miri)`**. Round 3129's record names about 45 s more (the chain's damage and the
   raw fallback at 150 words). Cost: little, but it moves the job from about 24¾ to about 24 minutes, still
   past half the ceiling, so it does not answer the rule alone; each further cut trades a test's shape for
   time, and ADR 9230 already took the cuts that kept every window and arrangement.

Option 3 may be taken beside option 1; it is not offered as a substitute for it.

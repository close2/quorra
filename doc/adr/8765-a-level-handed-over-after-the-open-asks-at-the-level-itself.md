# 8765 — A level handed over after the open asks at the level itself

Session 3071. Status: **accepted, tested** (`viewer-confined`'s
`a_level_handed_over_after_the_open_asks_as_in_process`). Answers the ordering ADR 8727 left as
found; ADRs 1616 (the late runner), 1627, 5447, 5486.

## What was seen

ADR 8727 tried opening the batch test's asking form with scripts off and handing the level over
afterwards, and the asking half then saw no question cross while the entry was typed. It was read
as a level change that did not reach the confined script worker.

## What it is

Nothing is lost. Reproduced through the worker and in process with the same form: opened at `off`
and given `on` or `warn`, both sides put the calculation's `app.alert` with the `Command::Scripts`
that handed the level over, and the entry typed afterwards reports that its calculation "waits
behind a script of this document that asked the person a question". The cause is ADR 1616's
`Viewer::supply_scripts`: a runner that arrives late walks Table 224's `/CO` over the values already
there, so that a total shows what its scripts compute from what was typed while they did not run,
and the walk is a run of the asking calculation. An open at `on` hands the runner over before
anything is typed and walks nothing, which is why the same entry asks there. The test looked for
the question in the entry's events and dropped the level's.

## The decision

No change to the product: the level reaches the worker's viewer, which hands every open document a
relay of a new number, and the window's runners follow the same command (`WindowRunners::told`).
CLAUDE.md's rule that a level changed at run time takes effect without reopening holds, and is now
a test at every level: the form is opened at `off` and given each of `off`, `on`, `warn` and *ask*;
each step's notes and questions are compared with the in-process viewer's; the question crosses at
the level for `on` and `warn`, after the person's yes for *ask* (the entry asks whether the scripts
run, and the walk follows the answer), and never at `off`, where the window is never called; a
batch of four commands sent while the question is held polls the window four times; and the
answered run resumes to the calculated value.

## Rejected

Walking `/CO` at an open at `on` as well, so that both orders ask at the same step: the open's
values are the producer's, which no script has yet had the chance to disagree with, and ADR 1616's
walk exists for values typed while the scripts did not run.

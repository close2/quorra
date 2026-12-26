# 10310 — A walk is owed by its own last green

Status: accepted, 2026-12-26. Context: ADRs 1036, 9366, 9782. Code: `tools/owed-walks.py`, `gates --train` in `tools/batch.sh`. Tests:
`tools/conformance/tests/train_walks.rs`.

## The question

Four walks were found red on `main` in two days, each by accident and each red for days: `fixed_documents`, `text_extraction`,
`selection_census` and `accessibility_census`. The merge had a command that would have seen all four, `tools/batch.sh gates --merge`, and
nobody ran it. Those who merged kept lists of their own, copied from one merge to the next, and a walk left out of the first copy stayed out.

The command had been left for reasons that were good:

- it took over three hours, and two of its walks were two hours and twenty minutes of that;
- it gave every walk the twelve-GiB ceiling that only one lane may use, so two merges could not run side by side;
- its clock walks wait for a quiet machine, and its device walks for the card, which may be away for days;
- it knew no way to go on where it had stopped, and no way to leave out what a small merge cannot have moved.

A hand-made list answers all four, and forgets.

## Decision

The question is asked of the walk and not of the merge: **has anything this walk can read changed since the tree it was last green on?**
`tools/batch.sh gates` writes down what every walk came to and on which tree. `gates --train` compares that tree with the one in the worktree
and runs the walk if a changed file is in the walk's reach. It says one line for each walk it leaves out, with the reason.

What a walk reaches is its own package but for its other test targets, every package of this repository that package is built from, its test dependencies, the programs built
beside it, the files at the root that decide a build, and the corpora. A module that its parent declares under `#[cfg(test)]` is in the reach of its
own package's unit tests alone. Documentation and tools count only where code the walk is built from names them.
A file nobody can place is in every walk's reach. A tree that is not known any more is answered by running the walk.

Three things follow without anybody remembering them:

- a walk one merge left out is owed by the next merge that touches it, however many lie between;
- a red walk is owed until it is green;
- a run that was cut short goes on where it stopped, because what was green on this tree is not owed.

A green is believed for seven days. Below the walk are programs and fonts of the machine that no commit records.

The walk's own last peak chooses its ceiling: six GiB, and twelve for one that came above four. No clock is run (ADR 9366). A device walk is
**held** while the card's hang marker stands, and is named as still owed. The command ends 0 only if nothing is owed, 1 if a walk is red, and 3
if one is held or due.

## Why leaving a walk out is safe

A walk is a function of the program, its data and the machine. The build decides which sources are in the program, and `cargo metadata` is asked for
that instead of a table kept by hand. If none of those sources and none of the data changed, the program is the same one, and its answer is too.
The change-to-gate map in `doc/todo/02-every-round.md` is judgement about which walk is *likely* to move, and stays what a round uses.

## What it costs

A change to one of the crates under everything still owes nearly every walk. That is the honest answer, and the two walks of hours are what
made it unaffordable (ADR 10311). A change to a window, to a tool or to a document owes few or none.

The record of last greens is this machine's. On a new machine it is empty and the first run runs everything.

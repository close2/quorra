# 10969 — Steps that were done once can be done to a folder

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** A wizard: pick commands, put them in order, set each one or have it ask, name the files, start, stop, read a report; lists can be
exported [A-actions, N-batch, T-batch, F-manual p. 176]. Power PDF watches a folder [T-watched]. Stirling PDF joins its tools into pipelines
[O-stirling]. It goes wrong when a wrong setting ruins two hundred files at once.

**In ours.** Every step exists as a verb of `crates/quorra-transform/`, one file for each command. No list of steps, nothing over a folder, nothing in
the window.

## Decision

Yes, small, and after the single features have windows.

1. Each of our operations' dialogues has, beside Save, **Do the same to other files…**: that asks for files or a folder and where results go. This
   covers most of what batch is used for, and there is no wizard to learn.
2. The first file is done alone and shown. Then **Go on with the other 211**.
3. A list shows each file as done, done with a remark, or refused with the reason. Refused files are left as they were; results never replace
   originals.
4. **Keep these settings…** (ADR 11050) saves them under a name, as a text file that the command line runs too.
5. A folder is not watched by us: a timer of the system with that text file does it.

**Beneath the window.** A plan file for `quorra-transform`, shared with 3462's work; one confined worker for each file, so one bad file cannot hurt
the next.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Three rounds.

**In charge.** This ADR for *Do the same to other files…*, the one entry for this in the window. ADR 11051 has the command that does the work and the
list it reports, ADR 11050 the file that keeps the steps, ADR 11052 the timer.

## Not chosen

- A wizard with a palette of commands: it is what the reviews call deep in the menus.
- JavaScript for batch work.

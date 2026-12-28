# 11050 — A task's settings are one file that the window and the command line both read

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3462.
Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** qpdf takes a whole job as a JSON file, and makes the same job from its arguments, from the file, from C and from C++, one table behind
all four [qpdf-api]. cpdf reads its arguments from a file [cpdf]. SumatraPDF takes a list of jobs, a line of JSON each [su-cli]. With a window: Stirling
keeps a sequence of tools under a name and writes it out as a file, in one form for its own window and in another for its watched folder, and signing in
is needed on the desktop [st-auto]. Acrobat's guided actions are made in a dialogue and can be exported and imported, for Acrobat only [a-auto].

**How it goes wrong.** What a person worked out in a window cannot be handed to a script, and the other way round. Stirling's two forms are the example.

**Better in a specialised tool.** qpdf's: one table, so an option cannot exist in one form and be missing in the other.

**Ours.** The archive converter has this for its losses: a profile or a configuration is a TOML file (`doc/profiles/`, `--config`). The other verbs have
arguments and nothing else (`crates/quorra-transform/src/bin/quorra-transform.rs:252`). Each verb is already a plan before it runs
(`pdf_transform::apply`), so the plan is the thing to write down.

## Decision

1. **A task file**: TOML, as the profiles are; one or several steps in order, each a verb with its options by the names the command line has. No
   passwords, no paths of the documents: those belong to the run.
2. **Command line**: `quorra-transform run steps.toml in.pdf -o out.pdf`; `--write-steps steps.toml` beside any verb writes down what was just asked,
   and does it too.
3. **Window**: every dialogue for a task has, at its foot, *Keep these settings…* and, in a small menu there, *Copy as a command*. The second puts the
   exact line for this system's shell on the clipboard. Kept tasks stand in the Document menu under *My tasks*.
4. One table states each option's name, kind and range, and the arguments, the file and the dialogues are read from it; a test holds them equal.
5. An unknown name in the file stops the run and is named with its line. A file for a newer version is said to be that.

Better than theirs, because the way from trying to repeating is one click and needs no account, no second format and no wizard.

**Systems.** The copied command is quoted for the shell the system has: PowerShell on Windows, the POSIX shell elsewhere.

**Beneath.** `crates/quorra-transform`: the options table and `run`. No clause: nothing new is written into a document. Between two steps the document
stays in memory, so a password is asked for once.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 3 rounds. **It comes first**: ADRs 11051 and 10969 stand on it.

**Left to the owner.** Nothing.

**In charge.** This ADR for the file that keeps the steps of a *task*. The settings of the *program* are ADRs 10754 and 10988: another file, and never
mixed with this one.

## Not chosen

- *JSON*, though qpdf has it: a person edits these by hand and wants comments; the profiles are TOML already.
- *A language with conditions* (mutool and SumatraPDF run JavaScript): whoever needs that has a shell.
- *Putting archive losses in this file*: the profile stays its own file, named by the step.

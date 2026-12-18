# 8414 — `quorra-transform` guards every file the run reads, from the list it fences

Session 3026. Status: **accepted**, built in `crates/quorra-transform/src/bin/quorra-transform/route.rs` (`read_files`,
`guard`, `fences`). Answers review 2472's T04. Tests: `quorra-transform` bin
`route::tests::a_file_a_flag_reads_is_an_input_the_output_may_not_replace` and
`verbs::an_output_named_as_an_attached_file_is_refused`.

## Context

A1413 refuses an output that is an input unless `--replace-input` says so. `route::guard` built the guard's inputs from
the positional arguments only, while `fences()` gave the worker every file a flag reads: `--attach`, `--config`,
`--output-intent-profile`, `--font NAME=PATH`, the configured press, and the CJK and LGC pack directories and their
files. `attachments in.pdf --attach notes.txt -o notes.txt` therefore embedded the notes and renamed the output over
them.

## Decision

`read_files` is the one list of files the run reads. `route` computes it once, and both `guard` and `fences` take it,
so a flag added to the grammar is fenced and guarded at once and the two sets cannot differ. A1413's answer is about
input files in general, and it now holds for each of these. The pack directory itself is in the list too, which costs
nothing: an output is a file, never a directory.

## Consequences

- An output named as a configuration, a profile, a font or a pack file is a usage error without `--replace-input`, as
  a document named as the output always was.
- The tools a configuration names are executed, not read, and are not in the guard. A run whose `-o` names one of
  them replaces the program file, which is the operator's own named act; this ADR does not extend A1413 to it.

# 11472 — The Windows window gets the flags through the strip's own calls, and carries the program that finds them

Status: accepted, 2026-12-31. Extends [11446](11446-the-windows-archive-carries-every-program-the-window-starts.md) by one program; stands on [11471](11471-the-strip-of-signatures-crosses-the-c-interface-as-lines-and-words.md).
Code: `.github/workflows/ci.yml`, the jobs `window` and `snapshot-window`.

## The question

What was changed after a signature is found by `pdf-difference-worker` (ADRs 11435, 11438). The strip is to show each place as a flag. Should the C interface get calls that ask for the comparison, collect it and report it, or should the flags arrive with the strip?

## Decision

- **No calls of their own.** The comparison is asked for, collected and said in `viewer_host::native_window`, which the window behind the C interface is built on like the others. A flag is a plate there, so the calls of ADR 11471 carry it: its shape, its words, its lines, and the press that goes to its place. Calls beside them would make the Windows window ask a second time for what the shared window has asked already, and the two could differ.
- **The program lies beside the window.** Without it the comparison ends with a sentence instead of an answer. The job that reads the window builds it, and the archive takes the one the Windows leg of the snapshot built. The README names it, with its grant for an AppContainer.

## What it costs

A host that is not one of our windows cannot ask for the comparison alone. If one wants to, its calls are a new decision. Until the shared window asks for the comparison, the program lies there unused.

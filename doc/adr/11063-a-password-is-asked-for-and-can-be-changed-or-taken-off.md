# 11063 — A password is asked for, and can be changed or taken off

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3462. Built by ADRs 11370 and 11374, all but *Copy as a command* of point 4.
Clauses: ISO 32000-2 §7.6.4. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** qpdf: a password as an argument, from a file or from the standard input, and `--decrypt` and `--remove-restrictions` as options [qpdf-cli].
pdftk: *PROMPT* in place of a password, and it asks [pdftk-man]. SumatraPDF: `encrypt` and `decrypt`, a password from a file or a variable
of the environment [su-cli]; its merge window asks when a file needs one [su-merge].

**How it goes wrong.** A password as an argument can be read by other users of the machine and stays in the shell's history.

**Better in a specialised tool.** pdftk, for asking.

**Ours.** A password comes through a descriptor only (`crates/quorra-transform/src/bin/quorra-transform.rs:3533`), which is right for a script and out of
reach for a person at a terminal. A new one is put on by descriptors beside another verb; taking one off is what `optimize` does by the way, and nobody
would guess it. `quorra-retrieve` and `quorrafs-projected` take no password. `doc/todo/57` §3 plans a prompt.

## Decision

1. **Where a person sits at a terminal and a document needs a password, the program asks**, without showing what is typed, three times at most. In a
   script it does not ask and ends with the status for *a password is needed* (ADR 11065).
2. **All our programs take it the same two ways**: that, or `--password-fd`; and `--password-file` for Windows, where descriptors are awkward.
3. **A verb**: `protect in.pdf -o out.pdf` asks for the new password twice; `protect --none` writes a copy without. `--owner` asks for the second kind.
4. **Window**: 10974's *Save a copy with a password…* and *without a password*. *Copy as a command* there gives `protect` without the password.
5. Taking off a password needs the one that opens. What the document forbids its reader is decided by the reader's level, as always.

**Systems.** The Windows console hides typing by its own call.

**Beneath.** Writing revision 6 exists. A terminal is asked for by the parent; the worker is handed the secret as today.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 1 round.

**Left to the owner.** Nothing.

**In charge.** ADR 10974 for the window; this one for the command line and for asking.

## Not chosen

- *An argument `--password`*, though all others have it.
- *A variable of the environment*: child processes and crash reports get it too.
- *A list of passwords to try, on other verbs than `archive`*: there it exists, and the owner has said no more is wanted round the conversion.

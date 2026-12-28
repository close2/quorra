# 11066 — One name with verbs behind it, that helps while one types

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3462.
Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** pdfcpu, mutool and pdftk are one program with verbs. SumatraPDF's reader is itself that program: `SumatraPDF cli <command>`, with examples
under `--help` for each, and a list of its commands in JSON [su-cli]. qpdf completes its options for two shells and has `--progress` [qpdf-cli]. veraPDF
and OCRmyPDF have one task each.

**How it goes wrong.** poppler has a program for each task and one has to know that *unite* is the word. cpdf's manual has twenty chapters of
options beside each other [cpdf].

**Better in a specialised tool.** SumatraPDF's, since whoever has the reader has the tools.

**Ours.** `quorra-transform`, `quorra-retrieve`, `quorra-draw`, `quorra-print`, `quorrafs`: five names, each good for something the others do not
mention. The first prints one usage text for all verbs (`crates/quorra-transform/src/bin/quorra-transform.rs:3136`), several hundred lines of it. No
completion, no manual page, no progress; a split of 1023 pages is silent for two minutes.

## Decision

1. **`quorra <verb> …` is the way in**: `quorra split`, `quorra check`, `quorra print`, `quorra text`, `quorra mount`. It starts the program that
   exists and is that program; the five names stay. A first word that is a verb and also a file in this folder is the file; `quorra -- split` says otherwise.
   The window's start pays one comparison of a word, counted by the launch gate.
2. **`quorra help`** lists the verbs in one line each, in five groups; `quorra help split` or `split --help` gives that verb's options, three examples
   and its statuses, on one screen.
3. **Completion** for bash, zsh, fish and PowerShell, and the manual pages, are made from ADR 11050's table when building, and lie in the packages.
4. **Progress**: on a terminal, after two seconds, one line that counts pages or files and goes away; never into a pipe; `--progress=json` for programs.
5. A mistyped option is answered with the nearest that exists.
6. **Window**: *Copy as a command* (ADR 11050) writes this name. The keys' help names the verb of each task.

**Systems.** On Windows a program with a window cannot answer in the console it was started from; a small `quorra.com` beside it does, by the system's
own rule which of the two is found first. Not seen running.

**Beneath.** `crates/quorra-transform`, and one look at the first word in the hosts.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 2 rounds.

**Left to the owner.** Whether `quorra` with a verb is right as a name.

## Not chosen

- *All of it in one file*: the viewer would carry the converter's code past the first page.
- *Dropping the five names*: scripts use them.

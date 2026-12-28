# 11051 — One command takes many files, and a bad one does not stop the rest

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3462.
Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** Acrobat: *All tools > Use guided actions*, add files or a folder, start; it can be stopped and taken up again, and ends in a full report
[a-auto]. veraPDF takes folders, several processes at once, and one report [verapdf-val]. pdfcpu validates a folder [pdfcpu-val]. Sejda does many files
in its paid edition [sejda-desktop]. OCRmyPDF does one file and gives a page of advice for the rest [ocr-watch].

**How it goes wrong.** Results land on originals or on each other. One broken file ends the run, or its failure is lost among two hundred lines.

**Better in a specialised tool.** OCRmyPDF's folder program: names that clash are given a number, skipped or replaced, as said beforehand; a result inside
the input folder is refused, since it would become an input.

**Ours.** One input for each run except `merge`. The parts are there: a locked worker for each document, statuses that tell a bad file (2) from our own
failure (6) (`crates/pdf-transform/src/lib.rs:1317`), a JSON report.

## Decision

1. **Command line**: every verb but `merge` takes several files and folders (`--recursive`). `-o` is then a folder or a pattern with `%f` for the
   name. `--jobs n` files at a time, by default as many as the processors and memory allow.
2. **Each file has a worker of its own**, so a file that breaks its worker costs itself only. Status 6, our own failure, stops everything; nothing else does.
3. **A result never replaces an input or an earlier result** unless `--replace` says so. A name taken gets a number, and the report says which.
4. **The report**: a line for each file as it ends, in JSON with `--report=json`; at the end the count of each status, and the names of all that are not 0.
   The run ends with the worst of them.
5. **Stopped and taken up**: `--skip-done` leaves out files whose result is there and newer.
6. **Window**: *Do the same to other files…* of ADR 10969, which runs the first file alone, shows it, and then goes on. The list is that report: done,
   done with a remark, refused and why; a click opens the file; *Try these again* takes the refused ones with other settings.
7. **The archive converter is left out** until the owner says otherwise (question below). `archive` keeps one file for each run.

**Systems.** A folder dropped on the window works on all. In a Flatpak the folder is one the person chose in the system's dialogue.

**Beneath.** `crates/quorra-transform`; the window calls it as it calls the archive worker (`crates/viewer-host/src/archiving.rs:425`). No clause.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 3 rounds; the window's list is counted in ADR 10969.

**Left to the owner.** His word of 2026-12-23, that only the conversion itself is our concern, named a batch run among the things not to build. Does it
hold for the *window* that does any task to many files, when the task is *archive*? Proposed: the general list may run it, and sorts nothing.

**In charge.** This ADR for the command and its report; ADR 10969 for the window, which is point 6 here.

## Not chosen

- *One worker for all files*: faster to start, and one bad file would end it.
- *Deleting originals after success* (Stirling's folder does [st-scan]): never.

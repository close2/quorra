# 3402 — What a confined window believes, asks and shows is bounded in every place

2026-12-27, a reading-and-fixing round over `07d9a8fc5`: a draft, gated by a build round. Mends review 3400 (C01 to C08). ADRs 10554 to
10556 are new; 10442, 10443, 10444, 10445 and 10448 were corrected in place, since none had landed. Q2897 was not used.

- **Lists (C01, ADR 10444).** Every list the confined wire reads goes through `Reader::run`, and a test reads the sources for a loop that does
  not. Beyond the two the review named, the tables of a display list and the arguments of commands and form calls went round it, and the lists
  of a script call had no bound for the message. The ADR had called the display list's cost small; one table could ask for over fifty gibibytes.
- **Fragments and claims (C03, C05, ADR 10442).** A fragment opens one document, and its chain ends. A claim ends with the document, the close or
  the file it was made about.
- **Dialogues (C02, ADR 10445).** A script's question and the password prompt wait in the confined GTK window's queue with the rest. A second
  password request is said, and its file declined to the worker, in both confined windows.
- **A question's words (C04, ADR 10555)** are escaped and bounded in the shared function; the GTK dialogues scroll and the card leaves out its middle.
- **A search nobody began (C08, ADR 10556)** is not gone on with.
- **The title of a long wait (C06, ADR 10448)** reads what waits as a close does.
- **The source reading (C07, ADR 10443)** goes past a declared test module, ends each statement where it ends, and knows `write!` and `dbg!`.
- **New, mended: the level for scripts was not held against the worker (ADR 10554).** At `off`, a worker that was taken over could put up a box
  asking for a password. The ADR's table says what such a worker may still do, and what stands in front of each.
- **Left.** `quorra-qt`'s dialogue does not scroll. An alert with buttons, and the prompt for the file's own password, have no level.

**Gates.** The round's own runs were named ones in the shared slot. On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.

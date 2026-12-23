# 3234 — A new worker has the edits the dead one had

2026-12-23, `pdf-viewer-lane7`, branch `round-3234`, on 7e3a63e0c. ADRs 9821 to 9827 (9828 unused); no question.
Closes review 3170's C06 by `doc/questions/A2670`, 3242-C04, and review 3247's C01 to C04. From a draft read beforehand.

- **C06** (ADRs 9821 to 9825): `viewer_host::kept_edits` keeps the editing commands of a confined window, at most 20 000 or
  64 MiB, and sends them once to the worker that replaces a dead one. Both confined windows use it; Qt and Windows start no such
  worker. Nothing is taken from the dead worker, and the new one's system calls are as they were.
- **An edit on its way as the worker died** is there once, for every kind of edit: `viewer-host/tests/edits_made_again.rs`
  compares the bytes saved then, and after two undos and two redos, with an undisturbed window's.
- **Edit, save, edit, a death, save**: both files hold what the window shows, in the GTK window too.
- **The levels** a person set stand after the restart; the list goes with them off, and an edit nobody judged goes behind them.
- **What ends the keeping** (an import, a markup over a search's result, the bound) is said as it happens.
- **The same file** is told by the time its record changed as well, which no program puts back (ADR 9823). The cost: a file whose
  permissions alone changed counts as another.
- **3242-C04** (ADR 9826): the no is checked as the yes at the scripts' question and the three sites of `confined/files.rs`.
- **3247-C01 to C04** (ADRs 9769, 9770, 9772 amended, 9827): next goes past a word on a page's first line; leaving full screen
  shows the panel asked for; an undo brings a file back to the list; only the panel that moved is built again.
- **The draft** compiled together with the changes to it and had no error of its own. Changed: a field left is told by the
  worker's focus, not guessed; a save and a print commit what was typed even when refused; a yes on its way at the death is kept;
  an import ends the keeping only when answered; departures for one document go ahead of the unjudged edit; an exchange is bounded
  in bytes. Added: a selection waits for the view it is made in, without which a markup after a page turn was said to be lost.
  Nothing dropped.
- **Tests first**: with the fixes mutated out, one at a time in `viewer-host` and together in the windows, each new test failed.
- **For the next round here**: `KeptEdits::answered` takes the focus; `kept_edits::together` splits exchanges;
  `Owed::Panels` carries which; new `quorra_owed_panel_remade`, `viewer_core::ONE_QUESTION_AT_A_TIME`, `FileBytes::metadata`.
- **Left**: an undo and its redo after a restart leave the unsaved mark on over saved work (ADR 9822).
- Ledger: no row moved. Teaching: Stage 2 of the form walk has a sentence on the kept edits, not stamped.

**Gates.** Exit 0: fmt, clippy, bins, windows, dotnet, doc, fuzz check, `corpus`, `raster_golden`, `drawn_while_read` and the
walks' programs, over every crate above `pdf-syntax`. nextest exits 100, 13279 of 13280: `header_and_library_agree` states the
number of the C library's functions and was not told of the new one. It was corrected after the run, and that file,
`unsafe_position` and clippy of the crate then exited 0. The audit expects no failure and none was one of its tests. Conformance
exits 100, 590 of 591, and again after the correction: the teaching stamps alone, each stale on the base too. `turn_path` 0 (12
witnesses, none outside) and `launch_path` 0 (49 counted figures, none outside; its clocks were not measured). `records` ran alone after this paragraph and exited 0.

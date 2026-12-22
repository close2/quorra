# 3200 — Printing audited whole: the job, the sheet and the Windows spooler

2026-12-22, worked in the worktree `pdf-viewer-audit3200`, on main at `d836292e2`. This is a read-only
audit of `print-job` and `print-windows`, and of the ways the GTK, Qt, winit and C hosts reach them.

Review: `doc/reviews/3200-printing-whole-audit.md`. Findings:
`doc/reviews/3200-printing-whole-audit/findings.json` (`3200-P01` to `P16`: 4 high, 10 medium,
2 low). The high ones:

- each page's own ticket is written into the package and never passed to the queue, so
  `--paper=auto` asks for no paper;
- a Landscape queue or dialog choice is not read, and the GDI route cuts the bottom of every page;
- a form on a page the writer sends as a raster is said to have lost its text, and a silent job
  refuses to print it;
- the press route keeps every page it has drawn ahead of its spool in memory.

What holds: the marks. The print intent is set once and taken back once, and the annotation flags,
the layers and Table 22's two print bits are each decided in one place every host asks. The findings
are about what happens after the page is right: a setting the last call leaves out, a failure
reported as a success, a cost with no bound.

3170-C07 was met again, unchanged, and not re-filed. One candidate was refuted from the code and six
were left out with their reasons; the review lists both, and what was not read, the integration tests
first.

No subagent was run. No owner question was filed. No ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and
it changed no code. No gate ran (0 of 0).

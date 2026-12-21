# 3174 — The hosts, the boundaries and the renderers audited as written since 2026-12-04

2026-12-21, worked in the worktree `pdf-viewer-audit3174`, on main at `a7599dc94`. This is a read-only
audit of the parts review 3170 left unread: `pdfua/`, the script engine and its worker, the C ABI, the
Windows sandbox, `print-job`, `viewer-gtk`, the rest of both rasterisers, the accessibility tree and
the media worker.

Review: `doc/reviews/3174-hosts-boundary-and-renderers-since-december-audit.md`. Findings:
`doc/reviews/3174-hosts-boundary-and-renderers-since-december-audit/findings.json` (`3174-H01` to
`H25`: 1 high, 12 medium, 12 low). The ones to take first:

- in a GTK confined tab, the password for a linked encrypted file is sent with the tab's own file, so
  that file is opened again without its edits under the other's name;
- a link that fails leaves its name standing, and a later save goes beside the wrong file;
- both confined windows end an edited tab when a linked file fails to open;
- a GTK confined window never says that edits are unsaved;
- every in-process window drops unsaved edits at a close without asking;
- a page count from a compromised worker aborts the window;
- a script's edits past the 4096th vanish, and a queued trigger runs on old fields.

Two repairs of earlier audits stopped one route short: ADR 9053 (H25) and ADR 9030 (H23).

What holds: `pdfua/`'s bounds and table, what a script may reach, the C ABI's pointers and handles as
far as read, the Windows sandbox and projection, the media worker, and the changed code of both
rasterisers. The review lists the alarms that did not stand and what was not read: parts of
two GTK host files, of the script engine and of the C ABI, and the rasterisers' unchanged code.

Four subagent sweeps were run; their leads were read again before filing. Findings of 2313, 2325,
2389, 2501 and 3170 were not filed again. No question was filed. No ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and
it changed no code. No gate ran (0 of 0).

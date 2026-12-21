# 3170 — The reading core, the saved file and the hosts audited as written since 2026-12-04

2026-12-21, worked in the worktree `pdf-viewer-audit3170`, on main at `a7599dc94`. This is a read-only
audit of what changed since `792ec57c3` in the parser, the page model, the renderers, colour,
signatures, the sandbox, the hosts and the Windows printer.

Review: `doc/reviews/3170-reading-core-since-december-audit.md`. Findings:
`doc/reviews/3170-reading-core-since-december-audit/findings.json` (`3170-C01` to `C22`: 7 high,
12 medium, 3 low). The high ones:

- a save with a filed attachment and an added annotation can write two objects under one number, and
  the attachment is lost;
- a save, an undo and another edit leave the document saying it is saved, and closing loses the edit;
- a function graph shared since ADR 5686 is walked as a tree, so a few kilobytes hold a page's
  drawing for ever;
- a field value whose array holds itself overflows the stack while the page is drawn;
- a name tree of templates that lists itself is entered 2^64 times on a signed, updated file;
- a confined worker's death drops the unsaved edits, and the window goes on claiming them;
- a page that carries transfer functions cancels a print to a press.

What holds: an update only appends and a second save after a first stands; the cross-reference and
stream readings; the one-byte image layouts and windows; the aliased converter; the protocol
decoders as far as read.

The hairline sweep that stands still under Miri is one test without a `miri` attribute; no page
reaches its cost. The review lists what was not read, `pdfua/`, the script engine and the GTK host first.

Four Sonnet sweeps were run (the confined boundary, the hosts, printing, recursion over arrays);
their leads were re-read before filing. Findings of 2038, 2466, 2478 and 2501 were not re-filed.

Question Q2670 was filed. No ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and
it changed no code. No gate ran (0 of 0).

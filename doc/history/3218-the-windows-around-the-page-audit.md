# 3218 — The windows around the page audited in every host

2026-12-22, worked in the worktree `pdf-viewer-audit3218`, at `4270a794a`. This is a read-only audit of
tabs, panels, search, zoom, settings and keys: `viewer-host`, `viewer-core`'s navigation, view, search,
selection and history, and the chrome of the GTK, Qt, `quorra`, C ABI and Windows hosts.

Review: `doc/reviews/3218-the-windows-around-the-page-audit.md`. Findings:
`doc/reviews/3218-the-windows-around-the-page-audit/findings.json` (`3218-H01` to
`H27`: 4 high, 11 medium, 12 low). The ones to take first:

- a search still reading when another document comes to the front never ends and keeps a core busy;
- a file attached to a later page is not in the Files panel the window sends the person to, and where
  two pages carry one name the wrong file is saved;
- closing a tab in `quorra` leaves the closed document's panels beside the other;
- `quorra`'s Pages panel shows the first document's miniatures for every later one;
- the answer to a question about a file goes to whichever document is in front;
- in the Windows host a click in the pane leaves the page's keys dead.

Most of them are one mistake: state of a tab kept by the window beside `Showing`, or the front
document taken for the one meant. ADR 5333's repair of the opening panel reached GTK alone, and
`doc/todo/30` holds no line for the others.

What holds: destinations, fragments and history, the key table, the reader's levels per tab, the
launch path, and the presentations' navigation. No window keeps a settings or recent-files file.
Two subagent sweeps read the confined windows and the Windows host; their leads were read again before
filing. The review lists what was not read: `viewer-core`'s `command`, `query` and part of `select`,
`viewer-host`'s smaller modules, the C ABI's entry points, and parts of `quorra-confined`.

Findings of 2307, 2309, 2325, 2375, 2388, 2394, 2396, 2470, 2473, 2501, 3174, 3206, 3208, 3212 and 3215 were
not filed again. No question was filed. No ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and it
changed no code. No gate ran (0 of 0).

# 3215 — A form's fields and what assistive technology is told, audited

2026-12-22, worked in the worktree `pdf-viewer-audit3215`, at `4270a794a`. A read-only audit of the
structure tree and its reading order, the platform tree, the view state's field files and the controls
of the toolkit windows.

Review: `doc/reviews/3215-a-form-s-fields-and-what-assistive-technology-is-told-audit.md`. Findings:
`doc/reviews/3215-a-form-s-fields-and-what-assistive-technology-is-told-audit/findings.json`
(`3215-A01` to `A17`: 3 high, 10 medium, 4 low). The ones to take first:

- a GTK drop-down or list box keeps its old option when the value changes any other way;
- a Qt drop-down with no value shows its first option as chosen;
- a hidden field named by a structure element is announced with its value.

Review 3211 ended while this round ran and had read `variable_text`, `appearance`, `annotation`,
`form` and `rich_text/layout`, so the time went to the tree and to the windows' controls. Its findings
and those of 2325, 2481, 2392, 2393, 2396, 2496 and 3174 were not filed again.

What Qt does with the first item inserted into an empty combo box (A02) is known and was not run; the
fix round's failing test settles it. No cost in A11 and A12 was measured. The review lists what holds,
the alarms that did not stand, and what was not read.

No subagent was used. No question was filed. No ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and
it changed no code. No gate ran (0 of 0).

# 3169 — XFA's data merge, layout and text audited

2026-12-21, worked in the worktree `pdf-viewer-audit3169`, on main at `a7599dc94`. A read-only audit
of `crates/xfa-form` and `pdf-model`'s generated page against XFA 3.3: the merge step by step, layout
and pagination, text, picture clauses, and what a hostile template can ask for.

Review: `doc/reviews/3169-xfa-merge-layout-and-text-audit.md`. Its findings are in
`doc/reviews/3169-xfa-merge-layout-and-text-audit/findings.json` (`3169-X01` to `X20`: 2 high, 15
medium, 3 low).

The high ones are pagination that lays pages for ever on two small templates, and radio buttons
drawn all off where their group is bound in the short format. The layout is wired into no product
yet, so its findings are owed before `doc/todo/78`'s next slice; four of the merge's are on a product
path now.

One claim in the tree did not hold: ADR 3917, `doc/todo/78` and a merge test say the exclusion
group's long format is built, and Example 4.61's own data does not bind.

No ledger row moved and no question was filed. The review names what was not read.

**Gates.** None ran: the brief makes this round read-only with no `cargo` command of any kind, and it
changed no code. No gate ran (0 of 0).

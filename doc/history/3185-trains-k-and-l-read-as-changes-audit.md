# 3185 — Trains K and L read as changes, before they land

2026-12-22, worked in the worktree `pdf-viewer-audit3185`, on `cf40bc312`. This is a read-only audit of
the twelve rounds from 3148 to 3159 stacked in two trains: each fix read as a change, and the rounds
read together.

Review: `doc/reviews/3185-trains-k-and-l-read-as-changes-audit.md`. Findings:
`doc/reviews/3185-trains-k-and-l-read-as-changes-audit/findings.json` (`3185-K01` to `K15` and `L01` to
`L05`: 2 high, 10 medium, 8 low). The high ones are both in train K, and both are a new output with no
bound on its size:

- K01: the XFDF file kept at PDF/A-4f and 4e writes an inherited value once for each field under it;
- K09: extracting an attachment decodes all of its related files into one list, in the window's
  process.

The medium ones a reader or a merge meets first:

- a file with related files is handed over twice, and the test misquotes the clause's example (K08);
- no counted row measures a page turn's work, and the turn gate's witness needs a worker the merge
  builds after it (K13, K12);
- a Tab at a page's edge can read the whole page tree once for each page (L02);
- GTK's shrink to fit now fits the sheet, so the printer's margins cut the page unsaid (L03).

What holds: the four kept files of the converter agree with one another and with the shipped profile;
the hidden form's entry; the cross-reference reader's new repairs against §7.5.4 to §7.5.8.4.

The review lists what was not read, the EPSG table's rows and the teaching pages among it. No subagent
was used. No question was filed. No ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and it
changed no code. No gate ran (0 of 0).

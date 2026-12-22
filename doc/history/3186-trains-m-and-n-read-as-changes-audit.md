# 3186 — Trains M and N read as changes, before they land

2026-12-22, worked in the worktree `pdf-viewer-audit3186`, on `a7fe62cdd`. This is a read-only audit of
`git diff cf40bc312..a7fe62cdd`: rounds 3161, 3160, 3162, 3163, 3164, 3165, 3177, 3175, 3176 and 3178 read
together, and each repair read as a change.

Review: `doc/reviews/3186-trains-m-and-n-read-as-changes-audit.md`. Findings:
`doc/reviews/3186-trains-m-and-n-read-as-changes-audit/findings.json` (`3186-M01` to `M05`: 1 high, 2 medium,
2 low):

- ADR 9558's walks of `/Kids` and `/Next` have no depth bound and remember references only, so a direct
  dictionary in an array it names itself is entered for ever, in the validator and in the converter (M01);
- a password typed in one tab is written into the same form's field in another by the next key (M02);
- an XFA line passes over a soft hyphen that fits where the next letter is wider than the mark (M03);
- undoing everything leaves the unsaved mark up where a script set a field at the opening (M04);
- a small line close under a large title is copied as one word with it (M05).

M01 should be repaired before train N lands. The five fix groups share no file.

No two rounds were found to have met badly in the merged text. The review lists the alarms that did not
stand and what was not read: most of one test file, the ends of two, and `pdf-font`'s comment changes. No question was filed. No ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and it
changed no code. No gate ran (0 of 0).

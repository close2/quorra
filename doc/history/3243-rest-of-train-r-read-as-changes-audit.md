# 3243 — The rest of train R, read as changes

2026-12-23, `pdf-viewer-audit3243`, `round-3243` at `acb3793f5`. Read-only. No ADR and no owner question (Q2744 unused).

- **Subject.** `4640f5f01` (3205) and `acb3793f5` (3231) of train R. Round 3240 was not in the train and was not read.
- **Result.** `doc/reviews/3243-rest-of-train-r-read-as-changes-audit.md` and its `findings.json`: eight findings, none
  high, four medium, four low, in five fix groups that share no file.
- **What holds the train.** Nothing.
- **New in it.** An FDF value for a field above others replaces typed text below it (C01); Qt's reversed job with odd
  pages prints the even ones (C04); a reply to an attachment without text does not open (C05); a sentence about paper
  that is not true of a printer that scales (C06); a reversed two-sided job out of order (C07); a button left out of a
  derived page (C08).
- **There before and wider now.** Two costs of an FDF import that no budget counts (C02, C03).
- **The joins.** 3231 with 3224 on a button's state: one function answers all. 3231 with 3228: C08.
- **Tried and dropped.** That the first button of a set is searched for once per button, that navigation nodes can run
  without end, that a wrong page count makes a sound file slower to open, and that a store's walk can recurse: each holds.
- **Not read.** The later tests of 3205, most test bodies of 3231, and the ledger rows of both.

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).

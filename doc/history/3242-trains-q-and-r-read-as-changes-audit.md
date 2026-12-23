# 3242 — The last of train Q and three rounds of train R, read as changes

2026-12-23, `pdf-viewer-audit3242`, `round-3242` at `d611f4837`. Read-only. No ADR and no owner question (Q2743 unused).

- **Subject.** Rounds 3238 and 3229 of train Q; `65c59b7ee` (3221), `0320fd1c7` (3228) and `d611f4837` (3224) of train R.
- **Result.** `doc/reviews/3242-trains-q-and-r-read-as-changes-audit.md` and its `findings.json`: four findings, none
  high, two medium, two low, in four fix groups that share no file.
- **What holds a train.** Nothing.
- **New in train R.** The converter refuses a default colour space past 32 MiB of copied dictionaries, where one shared
  object would need no copy (C02); a rebuilt page two nodes hold inherits from the wrong one (C03).
- **Left by train Q.** Nested replaced sections still cost the square of their number (C01); a no to a dead worker's
  question can settle the new worker's (C04).
- **The joins.** 3238 and 3224 changed the same functions of four windows. Both orders were walked by hand, fields left
  before the document changes and a question withdrawn with its file, and each means what both rounds meant.
- **Tried and dropped.** That a commit opens the waiting document before the next commit is sent, that a restarted worker
  makes the window give up typing, that a send tried again passes its descriptor twice, and that the least and greatest
  advance miss one between them: each holds.
- **Read.** The five diffs whole, but for the long ledger lines and the teaching pages of 3221 and 3228.

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).

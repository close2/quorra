# 3206 — A person's work on an open document, read from the press to the file

2026-12-22, `pdf-viewer-audit3206`, `round-3206` at `d836292e2`. Read-only. No ADR and no owner question (Q2707 unused).

- **Subject.** Filling, marking, undoing, saving and searching: `viewer-core`, `viewer-host`, `viewer-ffi`, the windows
  and `pdf-model`'s form, annotation and update code, for what changed since `b4fb6627c`.
- **Result.** `doc/reviews/3206-a-persons-work-on-an-open-document-audit.md` and its `findings.json`: 25 findings, three
  high, thirteen medium, nine low, in twelve fix groups.
- **The three high.** A yes given to one act is spent on another (W01). Free text drawn on a page that is not the current
  one is written on the current one (W02). The Qt window shows an unfilled drop-down list as holding its first option
  (W21).
- **Where they gather.** Five readers of a page's annotations ask the file and not the session. Five things are kept once
  for a window where each document or act has its own. Choice controls are not written back.
- **Read, and not read.** The review lists both. The largest part left is `pdf-model`'s `annotation.rs` and `appearance.rs`.
- **Tried and dropped.** A chosen file kept past an import (it is cleared), departures lost at a change of tab in GTK and
  Qt (they are parked), and the unformatted text in GTK's editable combo box (ADR 1604 records it as not done).

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).

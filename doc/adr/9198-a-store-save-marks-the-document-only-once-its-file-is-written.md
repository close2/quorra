# 9198 — A store save marks the document only once its file is written

Session 3125. Status: **accepted, built** (`viewer-core`'s `viewer/editing.rs`: `save_revocation`,
`save`, `write`; `open.rs`: `Store`, `Held::Save`'s `store`). Review 2470's V06. Context: ADRs 4215,
2763, 8415; ISO 32000-2 §12.8.4.3.

## The question

`Command::SaveRevocation` set `revocation_stored` and then asked for a save. That save could be
refused at the reader's level for `save`, held for an answer and answered no, or fail; the mark stayed
in each case, so the next plain save appended the §12.8.4.3 store update the reader had not had
written. ADR 4215 makes the store sticky after a store save that was written, and that stands. Where
is the mark set?

## The decision

- **The request travels with the save, and the mark is set where the file is.** `Store::Fetched`
  rides into `Viewer::save`, into `Held::Save` when the level asks, and into `Viewer::write`, which
  sets `revocation_stored` once `written_with_scripts` has produced the bytes. A refusal, a `no`, or a
  failed save never reaches that line. Every other save passes `Store::AsMarked`, which writes the
  store only where an earlier written store save marked it.
- **"Written" is the core's word**, the bytes handed to the host, as everywhere else in the save
  path; the host's own write failing is ADR 8415's `Command::Written`, which governs the unsaved
  mark and not this one.

## What it costs

One field on a held question and one argument on two private functions. The test sets the held
question directly: the only signed fixture carries no XFA form whose `preSave` declines a save, which
is what raises that question under `ask` (`viewer::editing::tests::a_store_save_answered_no_leaves_the_next_save_without_the_store`,
which fails with the mark set before the verdict).

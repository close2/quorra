# 3483 — A damaged file saved whole

2026-12-29, `pdf-viewer-lane4`, `round-3483`, the join of `round-3478` and the ribbon's train. ADR 11065 points 3 and 5.

- **`quorra-transform repair`** writes a damaged file as a new one, opens it again, draws every page from both and says in plain words what was mended, what is lost and which
  pages are incomplete or empty. `--check` says it and writes nothing. ADR 11220.
- **What it finds that the reader's list does not say**: pages below a lost node of the page tree, and a cut through what was added to a file, which reads perfectly.
- **Found by comparing pages**: half a font packed anew is taken for the font, and the text is not drawn. Such a font is carried as it stands. ADR 11221.
- **Tried** on the corpus's damaged files and on whole ones damaged in four ways: cut, table written over, a hole of zeros, line ends changed. The counts are printed by
  `RAYON_NUM_THREADS=8 cargo test -p pdf-transform --test repair_corpus -- --ignored --nocapture`, which fails where a page of a copy draws otherwise; none does.
- **Tried by hand** on ISO 32000-2 cut at three quarters and with its table gone, and on a file of streams that unpack to far more than the limit: each ends with an account.
- **Left.** The window's line and *Save a mended copy* (ADR 11065 point 4): `repair::Account` is made for it. A transfer that changed line ends is not undone. A hole in a photograph or in
  text without packing is not seen.

**Gates.** On this worktree, on `6628d8c16` with this round's changes. `pdf-transform`, `quorra-transform`, `pdf-archive-convert` and `pdf-vfs`: clippy with every target and warnings as
errors, rustdoc, and their tests, 3043 passed and 45 skipped; the format check, the Windows lint and the fuzz targets' check exit 0. The corpus walk of `repair` exits 0. The documents'
tests: 609 run, one red, `every_ignored_test_is_run_by_the_merge_s_list_or_says_why_it_is_not`, for the new walk; it was given its line in `tools/batch.sh`, and the documents' tests that read
that file, the teaching stamps and `records` then ran green. No other walk ran: not `launch_path`, `turn_path` or the other writers' corpora.
Twenty-six stages of the teaching walks were stamped. The four of *How a document becomes PDF/A* are stale by this round and were read whole; the rest were stale by the join: there
the differences between 3478's files and the joined ones were read, and the walks searched for what they touch, not each stage from end to end. No sentence had to change.

# 3334 — A list of passwords, and a copy of a rebuilt file

2026-12-25, `pdf-viewer-lane5`, `round-3334` at `40d1b8676`. ADRs [10238](../adr/10238-a-list-of-passwords-is-tried-on-a-file-that-asks-for-one.md),
[10241](../adr/10241-a-file-whose-table-was-rebuilt-is-saved-as-a-whole-copy.md); the owner's A2797 (way 1) and A2805.

- **A list of passwords.** `quorra-transform archive --password-list <file>` tries each line on a file that asks for a password. The report
  names the line that opened it; the refusal counts the tries. `pdf-syntax` tries the list at every revision, 2 to 6. No window, no C caller and no
  .NET caller takes a list, because each converts a document already open.
- **A copy of a rebuilt file.** A save refused because the cross-reference table was rebuilt is offered as a whole copy in every window that
  offered one before, and to C and .NET callers through the event they have. Only the words and the condition changed.
- **What `save_round_trip` counts.** 88 saves were refused under the reader's default; 87 are copies now, each compared page by page with
  the document before the save. `poppler-742-0-fuzzed.pdf` is refused still, because its `/Root` names no catalog.
- **Seen red.** The loop over the list cut to two entries: six tests. The list read and not tried: three. The new condition of the offer taken out: four.
- **Not built.** Way 2 of Q2797, as the owner answered. No question asked.

**Gates.** `final.sh` once, over 38 crates. Exit 0: fmt, clippy, doc, bins, windows, engine, fuzz, corpus, raster_golden, drawn_while_read,
save_round_trip, archive_corpus, archive_held_face_corpus, dotnet-check. nextest exited 100, 14 645 of 14 649: this record's own paragraph, not yet
written; one name in a teaching walk, mended after the run; teaching stamps, of which the 15 stages only this round made stale are read and stamped and
the others are the train's; and `a_refused_release_leaves_none_of_the_others_held` of `render-raster`, which the hang marker of the graphics card
refuses. Conformance exited 100, 600 of 602, on the same name and the stamps. `fixed_documents` exited 101, 5 of 73, the five the base has red and round
3336 answers. After the run only that name, a time in ADR 10241 and this record changed. OWED while the marker stands: the device tests and the
counted `turn_path` and `launch_path`.

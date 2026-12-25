# 3325 — A comparison's reading is bounded at the files

2026-12-25, `pdf-viewer-lane4`, `round-3325` at `6a67224af`. Mends 3304-C06 of
[review 3304](../reviews/3304-a-signatures-reach-and-one-reading-draft-audit.md). ADR 10160.

- **The draft was read line by line.** It came from round 3314 as a patch. Its bounds hold for an honest file, and
  they stay as they were: four times the file for what is parsed, eight for the streams the walk enters.
- **One claim did not hold, and the code changed.** The draft marked a walk that stopped as doubtful and kept what it had
  found. A comparison of a file nothing was appended to does not ask for that mark, so a partial answer could have been
  used. A walk that stops now has no answer at all, and the comparison ends there.
- **One gap beside it is closed.** The pairs that put unmoved objects beside each other were opened without the key, so
  for a file held for its password they fell back on the documents at hand, and nothing counted those. They
  are opened by the key now.
- **The record was wrong about the second count.** It was said to stand for what object streams decode to. It
  stands for stream data that a stated `/Length` passes over. ADR 10160 is written again.
- **Honest files.** 353 signatures in 306 documents, 72 with an update behind them, were compared from disk.
  None was refused by a bound, and the most any step read was 1.98 times its file.
- **A refusal is said.** `notes.rs` words it in the report on the signature, and `signed_revision.rs` in its answer to
  a request to see the signed revision. Neither changed.
- **Seen red.** Each part was taken out alone and its own check failed: the walk's bound, the reading before the
  ranking, the bound of `still_reached`, seven ways for eight, and the key. All pass with the parts back.
- **Still open.** The signed revision's page tree and form are read before any bound. ADR 10160 says how far.
- **Teaching.** Stage 5 of how a signature is verified says the new refusal. It is not stamped: seven other files had
  made it stale before.
- **Question.** None. Q2824 and ADRs 10200 and 10201 are unused.

**Gates.** One run of the whole chain. Exit 0: fmt, clippy, bins, the Windows lint, nextest (14 074 of 14 074), the
`engine` tests, doc, fuzz and `corpus`. Exit 100: conformance, 600 of 602: `evidence` for review 3303, the base's,
and the teaching stamps. Exit 101: `launch_path`, two counted rows of `opt_demo.pdf`, which holds no
signature: `open_kinstructions` 313.066 against 313, the base's, and `peak_anon_mib` 6.188 against 6. Run again
alone it exits 101 for the first only, at 313.041; the second read 5.719. `records` ran alone after this paragraph,
exit 0. No clock was taken.

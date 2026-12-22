# 3236 — A signature report ends, whatever the file names twice

2026-12-22, `pdf-viewer-lane4`, branch `round-3236`, on train P. ADRs 9829 to 9832 (9833 to 9836 unused); no question.
Review 3235's findings C01, C02, C03, C06, C07, C09 and C10.

- **C01** (ADR 9829): the kids below added signature fields are walked once, each object entered once, and a new signature
  is followed back up. No depth bound, so no cut to say. Nine objects of thirty references each: the old code was stopped
  after 114 s, the new one reads some 250 entries. The file is a seed of `signed_document`.
- **C06** (ADR 9829): the four walks named, and a fifth and sixth with the same shape: the appearances that changed
  annotations claim, and those of timestamp fields. Counted in entries read at 100 and 200 members before the fix: 20 400
  and 80 800, 20 100 and 80 200, 10 200 and 40 400. Each now at most doubles, within a margin of a quarter.
- **C02** (ADR 9830): an object the signed revision named and did not define is ranked by what it was named for. A page's
  `/Parent` and `/Resources` are the same case, and the finding did not name them.
- **C07** (ADR 9831): an instantiated page agrees with its template on every Table 31 entry but a closed list.
- **C03**: a 3D stream an annotation names directly is judged with or without `/Type`.
- **C09** (ADR 9832): `state-of-play.md` says a redacted page's own files stay and are named. **C10**: a print job that
  cannot be watched is cancelled like one that cannot be written. No test: the crate has no seam for that failure.
- **Tests first**: those for C01, C02, C03, C06 and C07 failed on the old code, C06's with a counter put into it.
- **Found and fixed**: a signature deeper in the signed form than its walk goes was a new one when an update rewrote it,
  and permitted at level 2. The signed dictionary is asked.
- **Real files**: 1 345 signed files, old code beside new, every kind, level and `/FieldMDP` ranking: no line differs.
- **Left, in the queue** as 3236-S01 to S03: a defined object reached both as an annotation and as something else; three
  products of two counts where many objects share an array, a content or a signature value; a field naming an unchanged deep signature.
- Ledger: §7.3.10, §12.7.4.1, §12.7.7, §12.8.2.2.2 and §12.8.2.4, tests and notes; no status moved. Teaching: one sentence
  in Stage 5 of the signature walk; the stage was not re-read against the ten files the train changed, so not stamped.

**Gates.** Exit 0: fmt, clippy, bins, windows, nextest (10909 passed), doc and fuzz check, over `pdf-signature`,
`pdf-archive`, `print-windows` and their reverse dependencies. Conformance exits 100 on the teaching stamps alone (571 of
572 pass). `signed_document` ran 121 s from its seeds, 60 602 inputs, no artefact. The validator over the veraPDF corpus,
2 908 files each held to seven targets, old code beside new: no line moves, so C03 rests on its unit test. `launch_path`
and `turn_path` were not run. `records` ran alone after this paragraph and exited 0.

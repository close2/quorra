# 3210 — A signature's answer is never better than the file supports

2026-12-22, `pdf-viewer-lane6`, branch `round-3210`. ADRs 9701 to 9706 (9707, 9708 unused); no question. Review 3201's
findings T01 to T10 and T12 to T14, all in `pdf-signature` and its report in `viewer-core`.

- **T07, T08** (ADR 9701): the certification, lock, rights, signer and reason are read from the signed prefix alone. A
  later copy of the dictionary is said to be one; bytes after the range that were not compared withhold the word.
- **T01, T02** (ADR 9701): a redefined object is ranked by its state in the signed revision and every way that revision
  reaches it (`revision/reach.rs`). **T06**: an instantiated page is its template whole, and the kept kids keep order.
- **T03** (ADR 9702): a signature taken away or changed, and an unsigned signature field, are kinds no level permits.
- **T04** (ADR 9703): a locked field is its value, appearances and inherited entries, and its removal.
- **T05**: `/Info` and `/Encrypt` are compared. `/ID` is argued: it names the file, and dozens of corpus files with a
  second signature replace both its halves.
- **T10**: a kid that inherits `/FT /Sig` is listed. **The walks**: a cut is said, and no lock is held for one.
- **T12** (ADR 9704): every certificate is held to the time by itself; so is a time-stamping unit's path.
- **T09** (ADR 9705), **T13, T14** (ADR 9706): the signer's `extKeyUsage`, the whole `CertID`, the responder's validity.
  RFC 6960 and RFC 9336 were read at the RFC Editor's site; the tree does not hold them.
- **Tests first**: those for T01 to T08 failed on the old code, T08's for its reason: a broken `startxref` was already
  not valid there, so the finding's *valid* was not reproduced. T09 and T12 to T14 fail with their fix taken out.
  T10's was written with its fix and not run without it.
- **Siblings fixed**: an `invalidityDate` later than the revocation postponed it; a document timestamp whose authority
  was compromised proved an instant; three places compared signatures by their whole dictionary.
- **Real files**: 1 150 signed corpus files (1 449 signatures) before and after, the part of the cache a search had
  reached when its time ran out. No signature that states a level changed its answer. Three rank better at levels 2 and
  3, their `/Annots` or `/Fields` being arrays of their own, one is newly listed, and 25 differ in counts only.
- **Changed for honest files**: an approval signature on a file only a user password opens loses *valid* once updated,
  since the prefix is opened with none; an empty signature field added after a level 2 certification is not permitted.
- **Left**: the report takes a CRL's times without checking its signature; an update's object streams are unclassified;
  the signature walks of `pdf-archive-convert` and `pdf-transform` (other lanes' files) were not changed.
- Ledger: §12.7.4.1, §12.8.1, §12.8.2.2.2, §12.8.2.4, §12.8.3.4.8 and §12.8.5.3, tests and notes; no status moved.
  Teaching: Stages 3 and 5 of the signature walk re-read whole, corrected and stamped; 1, 2, 4 and its overview not.

**Gates.** Exit 0: fmt, clippy, bins, windows, nextest (10780 passed), doc, fuzz check, over `pdf-signature` and its 32
reverse dependencies. Conformance exits 100 on the teaching stamps alone (571 of 572 pass): the stages it names are the
base's, and those whose files this round changed and did not re-read. `launch_path` and `turn_path` were not run; over
the corpus files above the comparison took 5.4 s where it took 3.2 s. `records` ran alone after this paragraph.

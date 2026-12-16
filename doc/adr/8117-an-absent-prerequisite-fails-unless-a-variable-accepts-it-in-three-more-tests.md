# 8117 — An absent prerequisite fails unless a variable accepts it, in three more tests

Session 2989. Status: **accepted**. Finding 2488-X04 (the sites ADR 8009 left). Context: ADR 8009
(the construction), ADR 0004 (no test passes by skipping), review 2311's T06.

## Decision

Each site now makes its judgement, or fails naming what is missing, unless a named variable says the
judgement was knowingly not made; the run then prints "not judged" with what was not judged.

- `viewer-confined/tests/confined.rs`: `corpus_bytes` fails when `doc/pdf.js` is not checked out
  unless `PDFVIEWER_CONFINED_WITHOUT_CORPUS` is set. CI's `submodules: true` checks it out, so CI
  judges every document. A checkout that holds the corpus but not the named file fails whatever the
  variable says: that is a wrong name, not an absent prerequisite.
- `pdf-vfs/tests/a_replace.rs`: a process of one group cannot tell a kept group from a given one, so
  F07's group assertion held unmade; it fails unless `PDFVIEWER_VFS_ONE_GROUP` accepts that.
- `viewer-host/tests/every_warning_is_told.rs`: the source walk has no prerequisite to be absent —
  every crate is in the checkout — so a directory, entry or file it cannot read fails the test,
  with no variable. A file beside the crates in `crates/` is not a crate and is passed over by kind.

## Left

`viewer-ui`'s `launch_path` under `PDFVIEWER_LAUNCH_XFA_READ` already prints "NOT JUDGED, any
figure", and the finding asks that such a run exit as a failure. That is the gates' exit, which
review 2387-Y24 and the round holding `launch_path.rs` decide; it is left to them.

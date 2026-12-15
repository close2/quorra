# 7565 — The validator's JSON reaches callers through `archive-check`, not a new verb

Session 2920, an archive round. Status: **accepted and built** (`tools/pdf-retrieve/src/main.rs`'s
`archive`; `tools/pdf-retrieve/tests/archive_check.rs`). `doc/questions/A2355`'s amendment, `A22`; RFC 0006
section 10 item 8; RFC 0002 sections 4.1, 4.4 and 4.5; ADRs 7509, 7510.

## The question

A2355 asks that callers can tell real breakage from findings the ecosystem accepts, and ADR 7510 built
`Report::to_json` (`pdf-archive-report/1`) without a command. The brief proposed `quorra-transform archive
--report=json`, or a `validate` verb on that program.

## What the tree already says

The validator has a command, and the owner named it. RFC 0006 section 10 item 8 recommended `pdf-retrieve
archive-check`, because RFC 0002 section 4.1 draws the line at "it answers questions, this one makes files" and a
conformance verdict is an answer. `A22` took the names: `quorra-transform archive` and `quorra-retrieve
archive-check`. ADR 7510's sentence that the validator has no command of its own was wrong. `archive-check` wrote
a schema of its own that carried no tolerance and no cut.

## Decision

- **`quorra-retrieve archive-check` answers with `Report::to_json`**, schema `pdf-archive-report/1`, including the
  tolerance of each failed place. Its own writer (about 150 lines) is gone. Nothing is lost: the schema carries
  every judgement, met ones too, and their `asks`, erratum, clarification, notes, the outside-validation and
  unchecked reasons, plus the cuts, which the old shape never had. `conforms: bool` becomes `verdict`.
- **The exit status stays as `archive-check` defines it**: a non-conforming document is an answer, so the status is
  zero, and the verdict is in the JSON. A tolerance moves neither. The brief's "an error exit follows
  `Outcome::Failed`" therefore becomes: `verdict` follows `Outcome::Failed` alone, and a failure of the program
  (an unknown target, an unreadable file) is the only non-zero status. `tests/archive_check.rs` runs the binary on an
  ECDSA-signed file: exit 0, `verdict` `does-not-conform`, the PKCS #7 row `failed` and `tolerated`.
- **No `quorra-transform validate`.** A second front door for the same answer would cross RFC 0002 section 4.1's
  line that A22 accepted, and would need an RFC 0002 section 4.4 exit status for "answered: does not conform",
  which that table does not have.
- **`quorra-transform archive --report=json` is unchanged.** Its subject is the conversion (RFC 0002 section 4.5),
  and its `archive` field already names each failed requirement and the decision taken (`Decided`). Carrying the
  input's tolerances there would change `pdf-archive-convert`'s report. That is a converter change, left for a
  converter round.
- **No human form here**: `quorra-retrieve` prints JSON and nothing else. `Report::render` remains the text form
  that the converter's reports quote.

## Costs

Any caller that read `conforms`, `failed` or `not_checked` must now read `verdict` and `judgements[].outcome`. No
caller in the tree did (`grep -rn archive-check` finds documentation only). `archive-check` still parses in its
own process, unconfined, as every `quorra-retrieve` question does. That was the case before this decision and is
not changed by it.

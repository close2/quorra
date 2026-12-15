# 7597 — `archive-check` parses the document in a confined worker

Session 2924, an archive round. Status: **accepted and built** (`tools/pdf-retrieve/src/confined.rs`,
`tools/pdf-retrieve/src/bin/quorra-retrieve-worker.rs`; `tools/pdf-retrieve/tests/archive_check.rs`).
`CLAUDE.md` principle 3; `doc/questions/A02`; RFC 0002 section 8; ADRs 0812, 0847, 2140, 5389, 7565.

## The question

ADR 7565's Costs: `quorra-retrieve archive-check` parses the bytes it is pointed at in its own process,
unconfined. Principle 3 puts the parse of a document in a process under seccomp-BPF and Landlock, with
no filesystem and no network. Does that rule reach a `quorra-retrieve` question?

## What the tree already does

Every front door that takes a document from a person and parses it whole confines the parse:

- `quorra-transform` runs each verb in `quorra-transform-worker`, and `--in-process` is a fallback the
  person names, said aloud (`A02`: "Yes, implement it \"now\""; ADRs 2140, 2141). RFC 0002 section 8
  gives the reason: "The suite must not become the unconfined route around the sandbox".
- `quorrafs` and the KIO face generate every file in `pdf-vfs-worker` (ADR 0847).
- `quorra-confined` draws through `pdf-view-worker` (ADR 0713).

`quorra-retrieve` was the one front door (`A05` names it among them) with no worker. Nothing in its
history argued that it should have none: it began as a reader of the specifications under `doc/`, and
`archive-check` (`A22`) gave it a question whose purpose is to be asked of files nobody vouches for.

## Decision

- **The rule reaches every `quorra-retrieve` question.** Principle 3 is about the bytes, not about the
  verb: `document`, `outline` and `text` parse the same untrusted file `archive-check` does. A JSON
  answer on stdout is not a reason to parse unconfined, as a file on disk was not for
  `quorra-transform`.
- **`archive-check` is confined now**, because a validator's input is by purpose the file nobody has
  vouched for, and the round owns that question. `quorra-retrieve-worker` closes what it inherited,
  confines itself with `Profile::Interpreter` unchanged, greets, then reads one question: the target,
  the path as text, and the document — its descriptor beside the header on Unix (ADR 0812), its bytes
  elsewhere (ADR 5389). It answers `pdf-archive-report/1` JSON (ADR 7565) or a sentence. The broker
  opens the file and checks the target word; it never calls `Document::open`. Faces come through the
  transport's port (ADR 0880), as for the other workers.
- **`--in-process` is the fallback, said aloud** as a `note` object on stderr. Where the worker is
  missing or does not start, the program says so and exits non-zero with nothing on stdout. It does
  not fall back on its own.
- **A protocol of its own, not the transform worker's.** `confined-transport` carries frames and
  knows nothing of their meaning, so each worker states its vocabulary. `quorra-transform-worker` runs
  the transform program, and `archive-check` is not a transform verb (ADR 7565 kept it off that
  program). Everything the confinement rests on is the tree's already: the profile, the greeting, the
  close, the transport, the descriptor route.

## Costs

- The other questions still parse unconfined. They are owed the same route. The wire would carry the
  question's arguments and the answer's JSON; `tools/spec-md.py` and `tools/pdfa-text.py` would build
  the worker beside the program. Each answer would also be bounded by the worker's message budget.
- `inherited-descriptors`' caller census reads `crates/` only, so it does not name this worker, as
  it does not name `tools/stream-witness`. The worker's `main` is written in the census's form all the same.
- One more program to install: `tools/batch.sh`'s `install_binaries` names `quorra-retrieve-worker`.
- A worker start per question: a spawn and a greeting, which is small next to the parse it confines.
- `build.rs` uses `build_stamp.rs`, which finds the transport's sources beside the manifest it is given.
  A crate under `tools/` has no sibling `confined-transport`, so the script hands it the transport's
  own directory and names this crate's `src` as the sibling. The stamp covers the same two source
  roots as every other protocol's.

## Tests

`tests/archive_check.rs`: the worker greets confined (`is_enforced` on Linux and macOS); the confined
report is the `--in-process` report byte for byte, and both are the PKCS #7 ECDSA case's; and with
`QUORRA_RETRIEVE_WORKER` naming no program, the program answers nothing on stdout and exits non-zero,
so the unconfined process has no route to a verdict but the worker's.

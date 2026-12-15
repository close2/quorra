# 7629 — every `quorra-retrieve` question is answered in the confined worker

Session 2928, a validator round. Status: **accepted and built** (`tools/pdf-retrieve/src/answer.rs`,
`tools/pdf-retrieve/src/confined.rs`, `tools/pdf-retrieve/src/bin/quorra-retrieve-worker.rs`;
`tools/pdf-retrieve/tests/confined.rs`). `CLAUDE.md` principle 3; ADRs 0812, 4123, 5389, 7565, 7597.

## The question

ADR 7597 decided that principle 3 reaches every `quorra-retrieve` question — "the bytes, not the
verb" — and confined `archive-check` alone, leaving the others as a cost: `document`, `outline`,
`sections`, `structure`, `page`, `text` and `section` still parsed the file a person handed the
program in the program's own process. Which of them read untrusted bytes, and how do they cross?

## Every verb reads the document

All eight open the file the person names and parse it: seven through `Retrieval`, which walks the
page tree, the outline and the label tree before it answers, and `archive-check` through the
validator. None answers from anything but that file, so **none stays in-process**. The one thing
the program does without a document — refusing a word that names no question, with its usage line —
reads no bytes of the file and happens before a worker starts.

## Decision

- **One answering function, run on both sides.** The JSON shapes moved from `main.rs` into the
  library's `answer` module: `Question::parse` reads the words after the path, and `answer` writes
  the text the program prints. The worker and `--in-process` call the same two functions, so the
  routes are byte-identical by construction, and `tests/confined.rs` holds each verb to it.
- **The question crosses as the words, not as a parsed value.** The broker parses them first, so a
  word naming no question or target is said without a worker; then it sends the command, the path's
  text and the words after the path, and the worker parses them again. A second encoding of
  `Question` would be a second place to keep in step with the parser; the words are already the
  program's interface.
- **ADR 7597's protocol, widened**: the greeting, the profile (`Interpreter`, unchanged), the close
  and the document's carriage (descriptor on Unix, bytes elsewhere) are its. The question frame now
  carries the command and a counted list of words; the answer frame is any answer. A refusal — a
  document that does not open, a page past the end, a section the outline does not address — is the
  sentence `--in-process` says, so standard error differs only by `--in-process`'s own note.
- **The scripts build the worker with the program.** `tools/spec-md.py` and `tools/pdfa-text.py`
  run `cargo build --release -p pdf-retrieve --bins` every time rather than only when the program is
  missing: a worker from another tree is refused by its greeting (ADR 4123), so the two are built
  together, and cargo does nothing where both are current. The snapshot workflow ships
  `quorra-retrieve-worker` beside `quorra-retrieve` on all three targets.

## Costs

- A worker start per question, as ADR 7597 priced it for one verb: now for every one, including
  `document`, whose parse is small next to a spawn. The scripts ask one question per document.
- An answer is bounded by the worker's message budget, half its address space. Over ISO 32000-2
  (`doc/ISO_32000-2_sponsored_EC3.pdf`), `text --logical` is 3.0 MB and `structure` 12.7 MB, each
  the same bytes both ways, far inside it. Past it, the worker refuses with the sentence that says
  so rather than truncating.
- **The routes decode JBIG2 and JPEG 2000 differently, and agree only where `pdf-sandbox-worker` is
  built.** The confined worker decodes in-process, inside its own confinement (ADR 0218);
  `--in-process` sends those images to `pdf-sandbox-worker`, and where that program is missing it
  reports each such page `complete: false` with the image `unsupported`. Over the specification,
  27 pages differed that way until `cargo build -p pdf-sandbox --bins` ran (trap 10), and none after.
- The answer functions are public in the library now, because two programs call them.

## Tests

`tests/confined.rs`: each of the eight verbs, asked of a fixture holding something for each to
answer, prints the same standard output confined and `--in-process`, and the confined run says
nothing on standard error; a page past the end is refused alike; with no worker, `text` answers
nothing; a word naming no question is said with no worker at all.

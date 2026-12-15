# 2928 — every `quorra-retrieve` question is answered confined, and the descriptor census reads `tools/`

2026-12-15, `pdf-viewer-lane5`, `round-2928` (`main` at aab843da9), a validator round. ADRs 7629, 7630.

- **Every verb reads the document, so every verb is confined (ADR 7629).** `document`, `outline`,
  `sections`, `structure`, `page`, `text` and `section` parse the file through `Retrieval`, and
  `archive-check` through the validator; none stays in-process. Only a word naming no question is
  answered without a worker, and it reads no byte of the file.
- **One answering function, both routes.** The JSON shapes moved from `main.rs` into the library's
  `answer` module (`Question::parse`, `answer`); the worker and `--in-process` call the same two, so
  the routes are byte-identical by construction. ADR 7597's protocol is widened: the question frame
  carries the command, the path's text and a counted list of the words after the path; the answer
  frame is any answer; a refusal is the sentence `--in-process` says. `Retrieval::over` and
  `pdf_retrieve::read` split `Retrieval::open`, which is unchanged.
- **Tests** (`tests/confined.rs`): each of the eight verbs gives the same stdout both ways over a
  fixture with something for each, and the confined run says nothing on stderr; a page past the end
  is refused alike; with no worker, `text` answers nothing; a bad word is said with no worker at all.
  Planted (the worker appending a space): all eight verb tests fail. Over ISO 32000-2, `text
  --logical` (3.0 MB), `document`, `outline`, `sections` and `structure` (12.7 MB) are identical both
  ways — once `pdf-sandbox-worker` is built: before, 27 pages differed, because `--in-process` sends
  JBIG2/JPX to that worker and the confined worker decodes in-process (ADR 0218; trap 10; in the ADR).
- **Callers.** `tools/spec-md.py` and `tools/pdfa-text.py` run `cargo build --release -p pdf-retrieve
  --bins` every time (a stale worker is refused by its greeting, ADR 4123). The snapshot workflow ships
  `quorra-retrieve-worker` on all three targets, described. `doc/state-of-play.md` says it.
- **The census reads every member (ADR 7630).** `callers.rs` walks the root manifest's `members`
  (`crates/*`, `tools/*`, `raster/crates/*`) instead of `crates/`; `CALLERS` names nine, with
  `quorra-retrieve-worker` and `tools/stream-witness`, both already in the form asked. New test
  `every_member_depending_on_the_crate_is_in_the_census` reads each member's manifest independently of
  the walk. Planted (walk filtered back to `crates/`): it names exactly `tools/pdf-retrieve` and
  `tools/stream-witness`, and the census's own test fails too.
- Ledger: no row touched. Owner audit files: none edited. No question. `doc/crate-map.md` left as it
  was (an edit owes three whole teaching walks a re-read; its row stays true). Stamps pass untouched.
  `-p` set: `pdf-retrieve` (no reverse dependency), `inherited-descriptors` (a test only). Left: none.

**Gates.** `final.sh` (both stamps 05fca523da40d00e): fmt 0, clippy 0, bins 0, windows 0, nextest 0 (34 of
34), audit-diff 0 (failed 0, expected 0), doc 0, fuzz 0, the validator's corpus 0; conformance 100, failing
only this paragraph's placeholder (539 of 540). A first run lost nextest, conformance, fuzz and the corpus to
the shared sccache resetting its connections (os error 104) and was run again whole. Conformance rerun
alone after this paragraph: 0 (540 of 540).

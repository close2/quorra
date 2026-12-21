# 9159 — The parallel-walk sweep reads `test-support/` and raw strings, and states its boundary

Session 3120. Status: **accepted, built** (`tools/conformance/tests/parallel_walks.rs`:
`read_directories`, `code_of`, `skip_raw_string`; test `the_sweep_names_what_is_planted`). Review
2474's G04. Context: ADRs 3941, 4251, 4252; trap 25.

## The question

The sweep that keeps corpus walks off `rayon`'s pool had three exits. First, a library's `src/`
was not read. Second, `tools/conformance/test-support/` was not read either, although nine test
crates take it in by `#[path]`. Third, a raw string holding an odd number of `"` desynchronised the
string reader, so the calls after it were hidden rather than counted once too often.

## The decision

- **`test-support/` is read** in every member, beside `tests/`, `examples/`, `benches/` and
  `src/bin/`.
- **A raw string is taken out whole.** `r"…"`, `r#"…"#` and `br"…"` are recognised where the `r`
  (or the `br`) does not end a name. The text up to the closing `"` and its `#`s is data, and its
  backslashes are not escapes. A raw identifier (`r#type`) is code. The planted test counts a call
  after `r#"a"b"#` and after `r"a\"`, and not a call inside a raw string.
- **A library's `src/` stays outside, and the module comment says so with its cost.** About two
  dozen library files make parallel iterators over bands, samples, strips and pages. That is nested
  work, the thing a walk waits on. Reading them would fill `HELD` with judgments no reading
  derives, and that is the list a derived population exists to replace. The cost: a corpus walk
  written as a `pub fn` in a library and called by a test is not seen. `corpus-classes` is the one
  library whose work is a walk, and its `src/` is read.

## Cost

One more directory per member (none holds a parallel iterator today), and a raw-string reader of
some thirty lines.

# 9302 — A test whose input is absent fails, or is ignored by name

Status: accepted. Session 3138. Answers review 2314's T05 (2311-T06's family) and records its D04
as a census. Clauses: none of the standard's; CLAUDE.md principle 5 ("a test's expected value must
be derivable") and the runner's own report.

## Context

About fifty tests returned early with a `println!` or `eprintln!` when a corpus file, the pdf.js
checkout, a machine font, an external program or a software adapter was absent. The runner counted
each as passed. A run without `doc/pdf.js` therefore reported every corpus test green having judged
nothing, and a reader of the summary could not tell the two runs apart.

## Decision

One construction for the family, decided by where the input comes from:

1. **An input the tree tracks** — a committed file or a submodule CI checks out (`doc/pdf.js`,
   `doc/corpora/*`, and `doc/specs` where the job fetches it) — is required. Its absence panics,
   naming the input and the `git submodule update --init` that fetches it.
2. **An input the machine supplies** that CI's Linux job installs (`fonts-dejavu-core`,
   `fonts-droid-fallback`, lavapipe, `poppler-utils`) is required there and ignored elsewhere:
   `#[cfg_attr(not(target_os = "linux"), ignore = "needs …")]`, and the body panics on absence.
3. **An input no CI job supplies** (a sloped or narrow machine face, the SafeDocs crawl cache,
   poppler's Python bindings) is `#[ignore = "needs …"]`, and the body
   panics on absence, so `--run-ignored` on a machine that has it judges rather than skips.

A loop that steps past one unreadable document of a population is not this case and stays: the
population is present, and the documents it reads are judged.

Left as they were: `pdf-transform/tests/split.rs`'s `what_a_piece_does_not_carry_is_named`, whose
fixture states none of the entries it looks for (it needs a fixture that does);
`accessibility_census.rs`'s floors, already an ignored test tiered by design; and `jpeg2000.rs`'s
skip when `opj_decompress` is absent, because `tools/batch.sh`'s `t2-jpeg2000` line and
`doc/todo/02` §2 run that test un-ignored on a merge machine without the decompressor — ignoring it
leaves the line running nothing, and requiring it fails every merge. Taking it needs the merge
machine to install OpenJPEG and the line to pass `--ignored`, which is the merge's to change. Its
`doc/pdf.js` absence fails, as case 1 says.

## D04: the texts the tree cites and does not hold

Counted by `grep -rcE` over `crates/**/*.rs` on this tree (the families, with the crates citing
them most): the Adobe JavaScript for Acrobat API Reference (pdf-model, pdf-script, viewer-core);
TN 5176 and TN 5177 and the Type 1 Font Format (pdf-font, pdf-archive-convert, pdf-archive);
OpenType (pdf-font, pdf-archive-convert); RFC 3161, 3986, 4055, 5480, 5652, 5755, 8017 and 8410,
FIPS 186-4 and SEC 1 (pdf-signature, pdf-pki, pdf-model, viewer-host); ETSI TS 119 312, 119 612
and 119 615 (pdf-signature, viewer-core) — TS 119 172-4 is held; PKITS (pdf-signature); RIFF, ASF,
SWF and AIFF (pdf-model, pdf-media-worker, viewer-host); ISO/IEC 13818-1 (pdf-model). `doc/md/rfc/`
holds RFC 3125 and RFC 5280 only. Each public text would need fetching with its provenance (A882's
precedent), converting into `doc/md/`, and the verbatim checker's sweep run over the crates that
cite it; 13818-1 is not public. Nothing here is fetched: a text a round fetches is a text whose
quotations then have to be reconciled, which is a round per family.

## Consequences

- A run that lacks a tracked input fails, which is the point; forks without `doc/specs` fail the
  tests that read it, as the conformance gate already does.
- An ignored test is counted as skipped by nextest and named by its reason.

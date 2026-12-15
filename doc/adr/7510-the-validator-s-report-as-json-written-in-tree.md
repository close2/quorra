# 7510 — The validator's report as JSON, written in-tree

Session 2913, an archive round. Status: **accepted and built** (`pdf_archive::json`, `Report::to_json`;
`crates/pdf-archive/tests/json_report.rs`). `doc/questions/A2355`'s amendment; ADR 7509; ADR 5725;
`pdf-transform`'s and `pdf-retrieve`'s `json` modules.

## Decision

`Report::to_json` writes schema `pdf-archive-report/1`, documented in the module comment of
`crates/pdf-archive/src/json.rs`. It carries every judgement in table order, with its row, citation,
outcome, reason, kept places, total, erratum, clarification, notes, withdrawn count and ADR 7509's
tolerance (per place, and `tolerated` per judgement), and it carries the cuts. The verdict word is
`Report::verdict`'s. A tolerance never changes it.

**The two forms are held to agreeing.** `tests/json_report.rs` parses the JSON with `serde_json` and
checks it against `Report::render`, section by section: the verdict line, the counts line, every
judgement in order, each failed row's headline and places, each tolerance and its evidence, the
unchecked rows and their count, the rows outside validation, and the processor count. This runs over
every target's report of a real document, and over synthetic reports for the tolerance cases.
`about_the_file` and the cut's site were moved out of `render` into shared helpers, so neither form
computes them separately.

**Written here, not by a serialisation crate.** The argument is `pdf-transform`'s: the shape is fixed and
never parsed, and escaping (RFC 8259 section 7) is a few lines. Depending on `pdf-transform`'s module
would point a library arrow from this crate to one that takes this crate only as a dev-dependency
(ADR 5725), and would pull the renderer into the validator's build. **The cost is a third copy of an
escaper**, about 30 lines. If a fourth writer appears, the copies should become one crate below all
three. `serde_json` is a **dev-dependency only**: an independent reader, so the test does not read the
JSON back with the code that wrote it. It is already in the lock as a dev-dependency of three crates.

## No command-line flag

The validator has no command of its own: `quorra-transform archive` converts, and its `--report=json` is
RFC 0002's report of the conversion. Adding a `validate` verb or embedding this schema in the converter's
JSON belongs to `quorra-transform` and `pdf-archive-convert`, and is left for a later round.

# 10270 — A bound is judged at a size the interpreter can walk

Status: accepted. Session 3339. Extends ADRs 6061 and 9230. Code: `crates/pdf-syntax/src/document/extents.rs`.

## Context

CI's `miri (pdf-syntax)` job was cancelled at its ceiling of 50 minutes; the run before it took 14. The last test the log names ended two
minutes in. The next, `objects_that_run_to_one_end_cost_the_file_once` (ADR 10092), makes four files of 20 000 overlapping objects and has
each read up to four times over. It is neither a hang nor undefined behaviour: natively it takes a fifth of a second.

## Decision

**Under the interpreter the test writes 60 headers and not 20 000.** What it judges is a ratio, how many times the file is read, and
the pass ends early at either count. With the bound taken out, 60 headers fail it as 20 000 do.

## Not chosen

- Declining the test under Miri, as a count's subject may (ADR 6061): the walk over overlapping objects is indexing code over a hostile
  file, which is what the job is for, and it can be had for a minute.
- A higher ceiling, or a filter in the workflow: the comment there says why neither.

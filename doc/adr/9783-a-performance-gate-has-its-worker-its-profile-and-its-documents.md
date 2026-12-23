# 9783 — A performance gate has its worker, its profile and its documents, or it fails

Status: accepted. Session 3229. Review 3213 findings E03, E04 and E06. Amends ADRs 0557 and 9455.
Code: `crates/render-raster/tests/turn_path.rs`, `crates/viewer-ui/tests/launch_path.rs`,
`tools/conformance/test-support/absent_documents.rs`, `tools/conformance/tests/sandbox_gates.rs`.

## Context

Three things have to be true before a figure of these gates is about this program, and each could be
false in a green run.

- **The worker.** `turn_path` drew its pages with whatever `pdf-sandbox-worker` lay in the build
  directory. Its comment said it needed none, because no page carries a CCITT, JBIG2 or JPEG 2000
  image. JPEG images have been decoded in the worker since ADR 4910, and at least five of the rows'
  documents carry them. ADR 9455 had measured pages drawing fewer commands without it. The gate that
  should have caught this, `sandbox_gates`, looks for the words `require_the_sandbox` in the file, and
  found them in the comment explaining why the function was not called.
- **The documents.** A row whose document is absent was counted on one line, and the gate passed if
  any other was there. `turn_path` writes one of its documents itself, so its assertion that one was
  there could not fail.
- **The profile.** The refusal of another profile's binary (ADR 9455) was called once, inside the
  ignored walk, always with the right profile. Nothing would have noticed it gone or turned round.

## Decision

1. **`turn_path` calls `require_the_sandbox`**, and the merge, `tools/bands.sh` and the day's run
   build the worker in the release profile ahead of it.
2. **`sandbox_gates` looks for a call with comments cut off**, and not for the function's definition.
   **An exemption that names some of the worker's filters names all four**, because a list that lacks
   one was written before that filter's images crossed and has not been read since. One that names
   none, because its gate interprets no page, stands.
3. **An absent document fails the run by its path.** `PDFVIEWER_CLOCK_GATES_WITHOUT_DOCUMENTS`
   accepts a checkout that lacks some, and the rows it has are still judged. A run with none of them
   fails whatever is set. The document a gate writes for itself is not counted among them.
4. **Each refusal has a test of its own, and a source check that the walk calls it.**

## What this costs

A worktree without `doc/pdf.js` or `doc/specs` checked out now fails both gates until it is given
them or says that it has none.

## Tests

`absent_documents.rs` holds the rule in both binaries. `sandbox_gates.rs` plants `turn_path`'s former
comment and expects the missing filter to be named, plants a comment that spells a call and a
definition nobody calls, and reads both walks for the two calls. Each gate has a `should_panic` test
of its refusal and one of the profile it accepts.

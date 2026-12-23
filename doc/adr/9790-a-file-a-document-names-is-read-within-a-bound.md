# 9790 — A file a document names is read within a bound

Status: accepted. Session 3230. Review 3226 finding J04. Code: `crates/viewer-host/src/policy.rs`,
`crates/viewer-host/src/policy/errors.rs`.

## Context

§12.7.6.4's import and the documents of §12.6.4.3 and §12.6.4.6 were read whole, on the window's own
thread, whatever the path was. A named pipe stopped the window for good; a file of many gigabytes was
allocated. The file a *person* chooses for a file-select control already had a bound and a check that it
is a regular file.

## Decision

1. **One function opens all three**, `bounded`: the kind is asked of the path before anything is opened,
   because opening a named pipe waits for a writer; the length is asked of the opened file.
2. **The limits are choices, since the standard states none.** `CHOSEN_FILE_LIMIT` for form data either
   way, and `LINKED_FILE_LIMIT`, 256 MiB, for a whole document. The refusal states the size and the limit.
   A person can still open such a file themselves, where it is read from disk in place (ADR 0809).
3. **A launched file that is not a PDF has only its first 1024 bytes read.** That is what decides whether
   it is a PDF or a program. Its size is no reason to refuse a film the person's own player opens.

## What this costs

A linked PDF over 256 MiB does not open by its link. The core takes a supplied document as bytes; reading
it in place would need `SupplyFor` to carry an open file, which is the change to make if one is met.

A path can change between the question of its kind and the opening. That race needs somebody who can write
in the person's own directory, and it reaches no further than the window waiting.

## Tests

`crates/viewer-host/tests/policy_errors.rs`: a sparse import over the limit and a pipe are refused; a
linked PDF over its limit is refused, a large launched film is handed on with its head alone read, and a
linked pipe is refused.

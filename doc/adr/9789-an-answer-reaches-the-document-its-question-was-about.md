# 9789 — An answer reaches the document its question was about

Status: accepted. Session 3230. Review 3226 finding J16. Extends ADRs 4363 and 8271's asker. Code:
`crates/viewer-host/src/native_window.rs`, `crates/viewer-host/src/native_window/requests.rs`,
`crates/viewer-ui/src/bin/quorra/{app,dispatch,files,window}.rs`.

## Context

A question names its document, and the core answers it for that document. A person can bring another
tab to the front while it waits. The window then did the rest of the act with the document in front:

- a converted copy, a file taken out of the document and (in quorra's own window) a save and a fresh
  copy were written beside the front document, a save under its name;
- a clip's relative path was resolved against the front document's directory;
- a print granted late was drawn from the front document, because a host draws the job of what it shows;
- a held field's list was dropped over the front document's page.

## Decision

1. **A path comes from the document asked about.** `path_of` and `directory_of` take a document and look
   at the one in front and the parked ones alike. A document closed since the question has neither, and
   the window says its asker is gone.
2. **An act drawn on the page brings its document to the front first**: a print, before the answer that
   grants it reaches the core, and a field's list.
3. **An answer that would bring a document to the front waits for a standing print**, as a tab chosen or
   a file arriving does (ADR 4363). It is held with its answer, the window says so in that rule's words,
   and it is carried out in the order given once the job is over, before a file that arrived during it.
   A `no` waits too where it grants a print of another kind: Table 22's bit 12 and §12.2's `/Enforce`
   ask how a job is printed, not whether.

`Asked::takes_the_front` and `takes_the_front` say which answers those are. The two windows ask the one
rule.

## What this costs

A front that moves because of an answer. The alternative for a print was to draw the job of a document
that is not in front, which no host's print path can do: it asks the window for its pages.

## Tests

`window/answered_for_tests.rs` in `viewer-ffi` holds five acts, each with a second document in front. All
five failed on the code before this decision.

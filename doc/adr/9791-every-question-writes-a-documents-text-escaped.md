# 9791 — Every question writes a document's text escaped

Status: accepted. Session 3230. Review 3226 finding J07. Extends ADR 8271. Code:
`crates/viewer-host/src/policy.rs`, `policy/launched.rs`, `policy/document_acts.rs`, `policy/media.rs`,
`submit.rs`, `trusted_list_fetch.rs`, `revocation_fetch.rs` in the same crate.

## Context

ADR 8271 has a link's and a remote file's question write control and direction characters as escapes: a
bidirectional override makes a target read as another one. The other questions printed the document's
string as it stood: a launch, a submission, a clip, an import, a script's name and first line, an
embedded file's name, a signature policy, and the two fetches.

## Decision

Every constructor of a question passes each string a document or an address supplied through
`shown_in_a_question`. The rule is held by one test over every constructor, so the next question is a row
in that test's list. The act itself keeps the string as the document wrote it.

## What this costs

A sentence *after* an act (a note, a warning) is left as it was. A window's status line strips controls by
its own rule, and nobody decides anything from it.

## Tests

`crates/viewer-host/tests/every_question_escapes.rs`.

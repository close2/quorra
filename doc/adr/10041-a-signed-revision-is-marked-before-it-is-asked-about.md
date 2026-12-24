# 10041. A signed revision is marked before it is asked about

Status: accepted. Session 3286. Finding 3206-W11. Clauses 12.8.1, 12.11.6.

## Context

A signature's signed revision is shown as a document that nothing changes (ADR 3992), and no script runs on it (ADR 8183). The
mark was put on the document open under the view's name after the open had returned. Where the revision states requirements this
program does not meet and the reader's level is to ask, the open returns with the document held and not yet open. The `yes` then
opened it without the mark, so it could be edited and saved, and it was not said to be a signed revision. If another document was
already open under that name, that document was marked instead.

## Decision

The document is marked when it is read, before any level is asked. The mark and the sentence about it travel with the document
while the question stands, and the sentence is said when the document opens. Handing a document the reader's settings gives a
marked one no script runner, so no later caller has to take the runner away.

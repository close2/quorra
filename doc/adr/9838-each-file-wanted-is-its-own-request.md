# 9838 — Each file wanted is its own request

Status: accepted. Session 3238. Review 3237 finding C02. Clauses: ISO 32000-2 §12.6.2, §12.6.3, §12.7.6.4, §12.6.4.3,
§12.6.4.4, §12.6.4.7, §12.7.8. Extends ADR 9837.

## Context

A document may want two files for one purpose before a host has answered for either: Table 29's `/OpenAction` imports one and
the first page's `/O` imports another, or one §12.6.2 sequence holds two imports. The host was asked about each and the
document remembered one, in a slot per purpose. The first answer was read as the second file's, the second was dropped without
a word, and a decline of the first named the second. The same slots were written by data a host fetched itself
(`Command::Respond`), which displaced an import still waiting, and an open action's import was asked for twice, once where it
was performed and once more where Annex O's `fdf` is. Within one sequence the later import replaced the earlier before
either was asked.

## Decision

`viewer_core::awaited` keeps a document's requests in the order they were asked, each with its whole action. A request is kept
in the one place its question is raised, so the place of a question among those of its document and purpose is the place of its
request. Settling a question (ADR 9837) answers that place, and `supply` takes the request found there: the bytes are read as
that file and a decline names it. A bare answer is still the oldest question's. Both lists hold the same number at most and
let go of the oldest.

Annex O's `fdf` is no longer kept with them before it is asked: the open asks for it last, by the same road.

A sequence that names two *documents* to go to still asks for one of each kind, the later: the reader ends on it, and what the
earlier showed would be replaced unseen. Two imports fill one document and both count.

§12.7.8's named pages stay one file at a time (ADR 1239). A second import met while that question waits adds its files behind
it rather than asking for the first again, and an answer is held to the file its question named. Where the document that
would answer is not the one in front, every file still wanted is declined and named, not the first alone.

## Consequences

- An open action's import is one question where it was two.
- A document that wants a file and is given bytes for no request does nothing with them, as before.
- A hold for §7.6.4.1's password is still one per viewer: a decline that names a question is about its request, and a bare
  decline of the held file's purpose is about the hold (ADR 1345).

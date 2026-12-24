# 9939 — A reopened document has its scripts' answer before its edits

Status: accepted. Session 3264. Review 3263 finding C09. Carries out ADR 9825 rule 4, which stands. Clauses: ISO 32000-2 §12.6.3,
§12.6.4.17. Code: `Command::Reopened` (`viewer-core`), `KeptEdits::reopened`.

## Context

At *ask*, the window gave the person's yes when the new worker asked. The worker asks at the first script it meets, which is one of a
field in the list, so up to 64 edits were made with no script to judge them: a validation script that had refused a value let it
through.

## Decision

**`Command::Reopened` goes to the new worker behind the open and ahead of everything else.** It carries two facts about the document:

- whether its first frame was on the screen before. The opening scripts then run now, once, and ahead of the edits, and the report
  counts as said;
- the person's answer about its scripts, if they gave one. The worker does not ask again.

An answer is about the file it was given for. Where the file has changed on the disk the answer is forgotten, and the new worker asks.

## Why one command

Two commands could be sent in either order, and one order runs the opening scripts before the answer that lets them run.

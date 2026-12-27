# 10442 — A worker's answer is believed once, and only where the person asked for it

Status: accepted. Session 3379. Finding 3208-B05. Amends ADR 9568 (`saving::Owed`, now gone). Builds on ADRs 9837 and 10370.
Clauses: ISO 32000-2 §7.11.4.2, §7.6.6, Annex O.

Code: `crates/viewer-confined/src/asked.rs`, called from `Confined` (`lib.rs`).

## Context

A confined worker reads a document nobody vouched for, and what it answers may be the document's choice. Some answers act outside
the window. `Copied` puts text on the clipboard, `Archiving` starts a conversion, `Printing` starts a job, `Saved` writes a file. Both
confined windows did what each said, whether or not anybody had asked. Only the saves were counted, in each window by itself.

## Decision

**The host's side of the wire holds each such answer against the command it answers, before a window sees it.** What was not asked
for is taken out and said in one sentence. The rule is in `viewer-confined`, so it holds for every window that has a worker.

| event | taken in the answer to | how often |
|---|---|---|
| `Copied` | `Copy` | once |
| `Saved`, `Appended`, `FreshCopyOffered` | `Save`, `SaveRevocation` | one of the three, once |
| `FreshCopy` | `SaveFreshCopy` | once |
| `Extracted`, a person's | `Extract` | the file and those §7.11.4.2 relates to it, at most 1024 |
| `Extracted`, a fragment's | an `Open` that carried a fragment | one document, and at most 1023 files beside it that are none |
| `Archiving` | an `Archive` of the same target and profile | once |
| `Printing` | `Print(Start)` | once |

Every other event passes, for one of two reasons:

- **It changes only what the window shows**: `PasswordRequired`, `RecipientRequired`, `Opened`, `OpenFailed`, `Closed`, `PageChanged`,
  `NeedsRender`, `Damage`, `Transition`, `Dirty`, `PassedNoEdit`, `Poster`, `Refused`, `Warned`, `ListOpens`, `AttachmentsChanged`,
  `LayersChanged`, `Reported`, `Searched`, and `Extracted` for a file that was only activated, which is offered by name.
- **The document may raise it at any moment**, a script's acts only at a level that runs scripts (ADR 10554): `OpenUri`, `Submit`, `NeedsFile`, `SignaturePoliciesPublished`, `Media`, `OperateMedia`,
  `Beep`, `Console`, `Asking`, `AskingToRunScripts`, `ScriptAsking`, `ScriptQuestionWithdrawn`. A script, a timer or a page's own
  action raises these honestly with no command before them. The reader's level for each stands in front of it, in the host.

The match has no catch-all arm, so an event added to `viewer-core` does not compile until it is given its place.

**Two answers come later than their command, and the claim waits with them.** A question at the *ask* level takes the claim along: a
yes releases it and a no ends it. The two questions of a print that is made either way (its fidelity, its scaling) do not end it.
A file under a crypt filter whose key the document opened without (§7.6.6) waits for the `Open` that brings the key, which sends the
same bytes again.

**A fragment opens one file.** Annex O's `ef` names one embedded file. What §7.11.4.2 relates to it may come too, as files, and no second
one that begins as a PDF does. What the opened file is opened at is the rest of the fragment, so it is shorter than the fragment that
was asked, and a chain of files that each open the next ends.

**A claim ends with what it was made about**: the document replaced or closed, the tab closed, the worker ended (its claims are its host's
own, made afresh with it), and another file opened in place of the one a key was asked for. A question about processing (§12.11.6) is
about a file that has not opened, so it outlives the one still shown.

## What it costs

- A worker that is taken over can still answer what *was* asked with a lie: other text than was selected, another conversion's
  bytes. The answer's content is the worker's; this decides only that there is one.
- 64 questions keep their claims. Past that the oldest is let go, and its yes then releases nothing.
- The number 1024 is a choice. The clause states none, and its example is a set of five.

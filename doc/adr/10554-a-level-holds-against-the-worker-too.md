# 10554 — The level for scripts holds against the worker too

Status: accepted. Sessions 3402, 3405 and 3425. Found while mending review 3400; findings 3404-C03, 3423-C02 and 3429-C05. Extends ADR 10442. Builds on ADRs 5382, 5398 and 5445.
Rule: `CLAUDE.md`, *A document's restrictions are the reader's to set*. Clause of the exception: XFA 3.3 page 642.

Code: `crates/viewer-confined/src/script_level.rs` (`ScriptLevel`), `asked.rs` (`forbidden`), `window_runners.rs` (`Runners::runner_for`).

## Context

Scripts are `off` by default, and then this window's side runs none. But the acts of a script reach the window as events the worker
raises, and nothing compared them with the level. A worker that was taken over could sound the bell, write to the console and, worst,
put up a dialogue that asks for a password, in a window whose reader had said that no script runs.

## Decision

**The host's side of the wire keeps the level it sent and takes out what the level forbids**, with one sentence, as it does an answer
nobody asked for.

| event | goes through where |
|---|---|
| `Beep`, `Console`, `ScriptAsking` with a box to type into | scripts run: at `on` and `warn`, and at `ask` after a yes for the document the event names |
| `AskingToRunScripts` | the level is `ask` |
| `ScriptAsking` with buttons only | always: an XFA form's own notice about a value is one, and needs no script |
| `ScriptQuestionWithdrawn` | always: it only takes a dialogue down |

**At `ask` nothing runs before a yes, and nothing after a no.** The window starts the script runner, on the worker's request, so it is the
window that declines: a request to run one of a document's scripts is answered as if no runner could be had.

**A yes is one document's.** The answer to the question names the document, and so does every event of a script's, so an event needs the
yes of the document it names. The yes goes when that document closes or another has opened in its place, and not when an opening was only tried
(ADR 10655). What stops an event and what stops a run keep it each for themselves, and both hear every answer of the worker's.

**A run needs a yes for one of the worker's documents, and not for its own.** The worker asks for a run under a number it makes up, and
nothing on this side says which document that is. Comparing it would hold against no worker that was taken over, since such a worker
could give the number of the document that was allowed. A worker for each document would settle it; a tab of the GTK window has one.

## What a worker that was taken over may still do

| what | what stands in front |
|---|---|
| open a link, send a form, open a file the document names or embeds, hand over or play media, fetch a policy | the reader's level for each, `ask` by default |
| sound the bell, use the console, ask for typed text | the level for scripts, `off` by default |
| copy, save, extract, print, convert | a person's own command, once (ADR 10442); the content is the worker's |
| put up an alert with buttons, titled with the document | none; the answer goes to the worker and does nothing else |
| ask for the file's password | none; the prompt names this window's file, and what is typed goes to the worker that has the file |
| show any page, any text, any list, move the page, end itself | none: showing the document is its work |

## What it costs

- A worker that was taken over can spend one document's yes on another's script, and can keep quiet about opening another document.
- A password typed for one file is in the worker's hands. It has no network; what could carry it out is a link or a form, at their levels.

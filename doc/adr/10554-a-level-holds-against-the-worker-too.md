# 10554 — The level for scripts holds against the worker too

Status: accepted. Session 3402. Found while mending review 3400. Extends ADR 10442. Builds on ADRs 5382, 5398 and 5445.
Rule: `CLAUDE.md`, *A document's restrictions are the reader's to set*. Clause of the exception: XFA 3.3 page 642.

Code: `crates/viewer-confined/src/asked.rs` (`Scripts::forbid`).

## Context

Scripts are `off` by default, and then this window's side runs none. But the acts of a script reach the window as events the worker
raises, and nothing compared them with the level. A worker that was taken over could sound the bell, write to the console and, worst,
put up a dialogue that asks for a password, in a window whose reader had said that no script runs.

## Decision

**The host's side of the wire keeps the level it sent and takes out what the level forbids**, with one sentence, as it does an answer
nobody asked for.

| event | taken where |
|---|---|
| `Beep`, `Console`, `ScriptAsking` with a box to type into | scripts run: at `on` and `warn`, and at `ask` after a yes |
| `AskingToRunScripts` | the level is `ask` |
| `ScriptAsking` with buttons only | always: an XFA form's own notice about a value is one, and needs no script |
| `ScriptQuestionWithdrawn` | always: it only takes a dialogue down |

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

- A yes stands for the worker's life, not for one document: a worker that was allowed the scripts of one file may beep over the next.
- A password typed for one file is in the worker's hands. It has no network; what could carry it out is a link or a form, at their levels.

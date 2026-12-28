# 10448 — Escape ends the wait the title offers to end, and what goes with it is said first

Status: accepted. Session 3379. Findings 3367-C04 and C06. Amends ADRs 10318, 10371 and 10320.

Code: `crates/viewer-ui/src/bin/quorra-confined/exchange.rs` (`ends_the_wait`, `holds_unsaved_work`, `may_be_a_fields`), `window.rs` (`would_lose_work`), `input.rs`,
`worker.rs`; the words in `crates/viewer-host/src/status.rs`.

## Context

While a worker is out for long, the title of `quorra-confined` says that Escape stops the reading. With a field focused, Escape was held
for the field, behind the answer that might never come: the title offered what did not work. And three changes were not counted where a
close or a stop says what is lost: a click that may be on a button, a button let go, and the first change of all while it is out.

## Decision

- **Once the title offers it, Escape ends the wait, whatever has the keyboard.** Before that, it is the field's and waits like any
  other key (ADR 10371). With Shift too while a field has the keyboard; on the page Shift and Escape stop a conversion, as they did.
- **The title says what Escape costs**: where something is not saved, that it is lost with the worker. It is the same reading a close uses
  (`would_lose_work`), so letters typed for a field meanwhile are named before they are lost and not after.
- **What waits counts as a change where it may be one**: a key a field may take, a click and the button let go. Only the worker knows
  what is under the pointer. The first change counts while it is out and when the worker is stopped over it.

## What it costs

- A click on bare page behind a busy worker is called a change it is not. ADR 10320 chose one sentence too many over one too few.
- Escape typed for a field just after the title changes stops the document in this window, and what is not saved is lost, as the title says.

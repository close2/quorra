# 11100 — An agent suggests, a person takes, and one task is one step of undo

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3463, at the owner's word of 2026-12-28. Clauses: ISO 32000-2 §7.5.6. Stands on 10987, 10802 and 10840.

## Context

The owner, 2026-12-28: *adding such a feature will need careful consideration for the Api (and ways to undo...)*.

**Elsewhere.** Programs for source code show an agent's work as a list of differences, taken or refused one by one. What the assistants of the PDF products
do before and after an edit was not studied for this: ADR 10987 has what the manuals say of reading.

**Ours.** Every edit is an entry in a log beside a document that never changes, and undo is a replay of the log up to a cursor
(`crates/viewer-core/src/open.rs:421`, `open/edits.rs:269`). A new edit cuts off what was undone. Each entry is one step; the entries read for this ADR
say nothing of who made them, nor that several belong together.

## Decision

1. **A task is one bundle.** An agent opens a bundle with a sentence saying what it is for, puts its edits in, and closes it. Nothing in it touches the log.
2. **The person sees it before it counts**: the list of ADR 10802, point 4, with page, before, after and a tick each. *Keep*, *Keep 41 of 43* or *Refuse*.
   Only then are the ticked edits entered.
3. **What was kept is one step.** Ctrl+Z takes the whole task back, and *What I changed* (10840) shows it as one line under the agent's name, which opens
   to its parts. Taking one part out afterwards follows 10840's point 4.
4. **A bundle says which state it was made from.** If the person has changed something since that one of its edits rests on, that edit is pale in the list, with the
   reason, and is not entered. The person's work is never written over.
5. **An agent undoes only by asking**: it may take back a bundle not yet kept. It has no *Undo* and no *Redo*, because a redo's tail is the person's.
6. **Bounds**: edits in a bundle, bundles waiting, and their bytes are counted, and what is over is refused by name.
7. **The commands are the window's.** What a window cannot do an agent cannot either; each new edit of the plan is offered to agents in the round after it has its
   window and its undo, not before.
8. No level lets an agent keep its own work. *Ask*, *warn* and *on* differ in how leave to suggest is given.

**Beneath.** A bundle as one entry in the log with a name and an author; the replay goes through its parts. In the saved file nothing marks an edit as an
agent's: the list can be written out (10840, point 7).

**Scope.** As each edit's own. The proposed test, *who gives the marks?*, is met by point 2: what a person did not take is not in the document.
`doc/products/scope-proposal.md` says so.

**Size.** Five rounds, estimated: the bundle and its replay two, the list two (less if 10802 stands), the commands at the door one.

**Left to the owner.** Nothing beyond the plan's own go.

## Not chosen

- *Edits at once, with undo as the safety net*: forty changes nobody looked at are forty things to find again, and undo helps only who has noticed.
- *An undo for each edit*: a person who refuses a task would press forty times.
- *A copy of the document for the agent*: two documents to bring together afterwards, which is comparison (10950) and not undo.

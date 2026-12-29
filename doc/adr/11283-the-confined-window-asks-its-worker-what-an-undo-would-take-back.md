# 11283 — The confined window asks its worker what an undo would take back

Status: accepted, 2026-12-29. Completes point 2 of ADR [10840](10840-the-past-is-a-list-in-plain-words-and-everything-is-in-it.md) for the confined windows. Follows ADRs 11166, 11197 and 11256.
Code: `crates/viewer-confined/src/protocol/steps.rs`, `crates/viewer-ui/src/bin/quorra-confined/commands.rs`.

## The question

The log of what was done is in the worker, and the window that is to say *Undo: note on page 2* is another process. How does the sentence get there, and when?

## Decision

1. **A frame of its own, `FRAME_STEPS`**, with a document's number one way and what *Undo* and *Redo* would do the other way. The core offers it as a method to its host, `Viewer::undo_and_redo`, and in this pair
   of processes that host is the worker. It is no `Query`: a `Query` has an entry of the C interface each, and that one has its own form of this list to come.
2. **The deed crosses and not the sentence.** The window words it with the same function as every other, and the worker, which read the document, cannot choose what this program appears to say.
3. **The window holds the worker to what the core makes**: no text longer than `MOST_CHARACTERS` and one, two pages at most, and nothing taken out inside a taking out. Anything else is a message refused.
4. **Asked while the list of commands is up, and at no other time.** `quorra-confined` has no menu, and *Find a Command* is where it names its commands. Opening the list asks once, behind whatever the worker
   is busy with, and an answer to a command while it is up asks again. The list does not wait: until the answer is in, *Undo* and *Redo* stand there with their own names and can be chosen.
5. **Then the one with nothing to do is dimmed**, with the reason every window gives.

GTK's confined window has neither a menu nor a list of commands nor a button for the two; its undo is a key. It has no place where the sentence could stand, and asks nothing.

*What I Changed* itself is not in the confined windows: neither has the panel's *About* with lines that open.

## Not chosen

*Sent with every answer*, so that it is always there: a line of text for every scroll, to be shown when a list opens.

# 11435 — The comparison with what was signed runs in a locked process of its own

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §12.8.1, §7.5.6. For [11103](11103-objects-tell-that-a-page-changed-and-pictures-words-and-strokes-tell-where.md), point 7.
Code: `crates/pdf-difference-worker`.

## Context

The comparison opens a stranger's file once for each signature, follows every changed object and draws pages twice. It may take minutes, and it may meet what a parser dies of. No part of it is
needed for page one. ADR 11103 asks for a locked process with a budget. The tree has eight such programs already.

## Decision

1. **A program of its own**, `pdf-difference-worker`, started by a window for one file and ended with it. It locks itself up with `Profile::Interpreter`, the one pages are drawn under elsewhere: no file, no
   network, four gibibytes of address space. It is given the open file, or its bytes where no descriptor crosses, and the password.
2. **The picture decoders are in it** (`Isolation::InProcess`), as in the other drawing workers. Without them two scans are two blanks, and every scan would be *cannot say*. A face the file does not embed is asked
   of the window's process over the port of ADR 0880, so both versions are drawn with what the window draws with.
3. **Time is bounded twice.** The worker ends its own answer after 20 seconds and gives it as far as it got, unfinished parts said to be unseen. The window's process kills a worker that spends a minute
   of processor time on one answer, or stalls ten times that. A whole comparison ends after twenty minutes.
4. **A worker that is lost costs the page it was at.** That page is *cannot say*, and another worker goes on with the rest. After two lost workers no third is started, and all that was not looked at is *cannot say*. A
   worker that is not there or does not open the file: the document is *cannot say*, once. **None of them is ever *nothing was changed***; `Report::is_unchanged` holds only where every page was seen.
5. **Two threads to draw on**, however many the machine has: beside it the page in front is being drawn, and that one is waited for.

## Not chosen

- **`quorra-transform-worker`.** It takes a command line and gives back files and lines of text, one run to an end. This is a conversation: a survey, then pages in an order that changes while a person scrolls. It
  would carry a second protocol, and every window's converter with it.
- **`pdf-view-worker`.** It has the document already, in the confined windows. But a page that takes twenty seconds would stand before the next page turn, and a crash here would take the open document with
  it. The other windows have no such worker at all.
- **A thread of the window.** Nothing would bound its memory, and it would draw hostile pages a second time without the lock.

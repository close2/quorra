# 11602 — A list of commands asked for before the document is there stays up

Status: accepted and built. Session 3547. For `quorra`'s own window. Builds on ADRs 11166, 10348 and 11574.
Code: `App::take_in` in `crates/viewer-ui/src/bin/quorra/window.rs`.
Clauses: none.

## The question

On a page that takes a second or more to read, Alt and Q put the list of commands up over a window that was still reading. When the document came, the list went, and what the person typed went to the page:
*make smaller* marked every word, put up a card and left a change. Pressed after the page was up the same keys worked.

The list went by ADR 10348's rule, that a card over the page goes when another document takes the front under it. Here no document was under it.

## Decision

**The list and what is typed in it stay as the first document is taken in.** What it offers is asked anew for every drawing of it, so it is the document's as soon as there is one. A document that takes the
place of another still takes the list down.

GTK's list and Qt's are windows of their own and always stayed.

Test: `a_list_of_commands_asked_for_before_the_document_is_there_stays_up`. Looked at in the three windows with the keys pressed at once, half a second and more than a second after the window came.

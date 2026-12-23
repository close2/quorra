# 9866 — A reply is threaded into a window the page has

Status: accepted. Amends ADR 9804. Session 3244. Review 3243 finding C05. Clauses: ISO 32000-2 §12.5.1, §12.5.6.2 (Table 172's `/RT`).

## Context

ADR 9804 gives a file attachment that states no text no window. The window's own reader knew that, and the function that
threads a reply into the window of what it answers did not. So a reply to such an attachment was sent to a window that is
not on the page. The page still showed the reply's own popup where it was open; a click looked for the other and did
nothing.

The two disagreed in two more cases: an annotation hidden by `/F` or by a hide action, and one whose `/Popup` is no
reference.

## Decision

`has_its_own_window` is the one answer to whether an annotation that states no popup has a window, and the window, the
thread and the group all ask it. It takes the view, because a hide action and a person's retyping are the view's.

A click opens the window the thread is shown in, and where the page does not show that one, the popup the annotation
clicked states. That covers the case left: what a reply answers states a `/Popup` that is itself hidden, which is a fact
about the popup and not about the annotation.

## Consequences

A reply that states no `/Popup` to an attachment with no text is still shown nowhere, as is any reply that has neither a
popup nor a thread with a window (ADR 1727).

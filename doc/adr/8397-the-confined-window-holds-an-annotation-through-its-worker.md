# 8397 — The confined window holds an annotation through its worker

Session 3024. Status: **accepted and built**. Context: ADR 8389 (the gesture and the question),
ADR 5069 (the answers held on the window's side), ADR 5101 (the positional questions at one point),
ADR 5005 (GTK's thread never waits on the pipe). Clauses: ISO 32000-2 §12.5.2 (`/Rect`), §12.5.5,
Table 167 bit 8, §8.11.3.1 NOTE 2. Held by `viewer-gtk` `confined::tests::arranging` and
`viewer-host` `tests/arranging.rs`.

## What was missing

`viewer_host::Annotating` asked a `viewer_core::Viewer`, and the confined window has none: its
viewer is in the worker, across a pipe the window's thread never waits on. The question
`Query::Annotation` already crossed; nothing asked it, and `e`, Delete and the drag did nothing in
`--confined`.

## The decision

- **The gesture asks an `Answering`, not a `Viewer`.** `Annotating::pointer`, `outline`, `grips`
  and `free_text_at` take `&dyn viewer_host::answering::Answering`; the in-process viewer is one,
  and so is the confined window's `Heard`. There is one state machine and both sides feed it.
- **The worker is asked only while the mode is on.** The batch carries `holding` — `None` outside
  the mode, `Some(held)` in it — and the courier then asks `Query::Annotation` at the pointer's
  point with the three positional questions, and of the held object by itself. `Heard` answers the
  point's only for the point asked and the object's only for the one held or the one under that
  point, as it answers the other positional questions.
- **A press whose answer has not crossed waits for it.** A press off the held annotation at a
  point the worker has not been asked about cannot be told from a press on nothing, so it is kept
  with its release, the question is asked, and the press is played to the gesture when the answer
  arrives. A press that grips the held annotation needs only where that annotation is, which the
  last exchange answered, and is played at once.
- **No pointer command crosses in the mode**: the press is the gesture's, so a link under it is
  not followed and a drag over text selects nothing. A move asks again about its point.
- **A handle pressed and let go in place is no edit.** The gesture remembered a body press's point
  but not a corner's, so a click on a handle sent a resize to wherever in the handle it fell; both
  now compare the release with the press.

## Choices, written down as choices

That a waiting press drops the drag between its press and its answer (it has not yet taken
anything to drag) and keeps only its release. No clause speaks to a pipe.

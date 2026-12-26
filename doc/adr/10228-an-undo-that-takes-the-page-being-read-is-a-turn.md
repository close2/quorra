# 10228 — An undo that takes the page being read is a turn

Session 3331. Status: **accepted**. Context: ISO 32000-2 §12.6.3 (Tables 197, 198), §12.4.4;
ADRs 10051, 10082, 10227; finding 3329-C03.
Code: `crates/viewer-core/src/viewer/navigation.rs` (`move_cursor`, `turned_from`),
`crates/viewer-core/src/viewer/outcomes.rs` (`apply`).
Test: `crates/viewer-core/tests/named_pages_and_threads.rs`.

## The problem

An undo that takes an added page away puts a reader who was on it on the last page there is. No
event said so: the window went on naming page 2 of 2 over page 1, and Table 198's `/O` of the page
arrived at, "\[a]n action that shall be performed when the page is opened", was not performed. An
import, a redo, and an undo with the reader elsewhere change how many pages there are, and no
window was told that either.

## The decision

- **The reader on another page is a turn, whatever turned it.** What a turn owes is one function,
  `turned_from`, which a page turned by a person and an undo both end in: the view at the page's
  top, `PageChanged`, the events of the page left and the page arrived at, §12.4.4's arrival. Once.
- **The page left performs nothing.** Its `/C` and its annotations' `/PC` went with it, with the
  objects they would act on. Performing them before the undo was considered: they would write into
  a page on its way out, and what they wrote elsewhere would then be undone or not by whether it
  fell before the step. A focus on a widget that is gone is let go without a `/Bl` for the same
  reason.
- **What the arrival does belongs to the document**, not to the person's log, as what any turned
  page sets off does (ADR 10051): the redo behind the undo stays.
- **A count that moved with no turn is told by the same event**, `PageChanged` with the page the
  reader is still on and the new `of`. A second event for the count would give
  every host a second place to keep it.

## Consequences

- A host may be told of the page it already shows. Each took that before: the page is told again
  once the outline is read (ADR 1543).

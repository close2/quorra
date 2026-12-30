# 11413 — A black-out mark stands in the list and is no comment

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §12.5.6.23, §12.5.6.3. Code: `crates/viewer-host/src/comment_list/entry.rs`, `crates/viewer-host/src/comment_list/acts.rs`.

## Decision

1. **A row *Black-out mark***, with the words under it; one the file brought says *in this file already*. It is counted by itself: *3 comments and 2 black-out marks*.
2. **It can be gone to and deleted, and nothing else.** Nobody answers it, ticks it off or gives it another colour. With comments chosen beside it, those acts are pale with the reason.
3. **`kind:black-out` finds them**, and neither `is:open` nor `is:done` does.

## Not chosen

- **Leaving them out of the list.** It is the one place that shows every mark of a long document, and a mark the file brought on page 40 is otherwise met by chance.
- **A list of their own.** A second list beside the first is a second place to look.

# 11380 — Several comments are done with in one step

Status: accepted, 2026-12-30. Builds points 4 and 5 of ADR 10832. Clauses: ISO 32000-2 §12.5.6.2, §12.5.6.3, §12.5.6.10. Code: `crates/viewer-host/src/comment_list/acts.rs`, `crates/viewer-core/src/command.rs`,
`crates/pdf-model/src/view/comments.rs`.

## Decision

1. **The chosen row holds what can be done with it**: *Reply*, *Done*, *Change*, *Delete*. They are the acts of ADR 11354's box and make the same edits; *Reply* and *Change* open the box at the comment's place, since
   that is where one writes. *Change* is there only for a note whose words are its own. An act a restriction or a lock forbids is dimmed with the reason.
2. **Shift and Ctrl choose several**, as in any list, and then the acts for several stand above the list: *Done*, *Accepted*, *Rejected*, *Delete* and four colours.
3. **What is done to several is one step to undo and one line in *What I Changed*.** `Edit::Comments` names them and the one deed. What cannot be done to
   one of them is not done to it and the others have it done, so that one locked note does not stand in the way of forty; past the bound of what is done at once nothing is done and the window says so.
4. **A colour is given to a note and to a mark over words.** Table 166's `/C` is their whole colour, and this program makes their appearance itself (§12.5.6.10). Every other annotation keeps what its
   producer drew, in which `/C` is at most one of the colours, and is left out of the act.
5. ***Done* on several that are not all done makes them done**; on several that are, it takes the state back. It is the reader's own state, under their own name (ADR 11356).

## Not chosen

- **An act on what the search left out.** What is not in the list is not chosen.

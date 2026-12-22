# 9569 — A link never replaces a document that has unsaved edits

Session 3180. Status: **accepted**, built in `crates/viewer-core/src/viewer/outcomes.rs` (`Place`, `place_for`,
`place`), `viewer/opening.rs` (`Arriving`, `answer_arriving`) and `interact.rs` (`Outcome::new_window`). Amends ADRs
1263 and 1264, whose reading of `/NewWindow` had two cases. Records 3175 and 3174 named the loss.

## Context

A remote or embedded go-to that replaces the open document dropped its edits with no question. ISO 32000-2 §12.6.4.3,
Table 203, on `/NewWindow`:

> If this flag is false , the destination document replaces the current document in the same window. If this entry is
> absent, the interactive PDF processor should behave in accordance with its preference.

The clause is about where the destination is shown. It says nothing about changes a person made, and it was read as
though "replaces" disposed of them. An absent entry had also been read as `false`, though the two sentences differ.

## Decision

Asked in the core, once, when a document is about to take another's place:

| `/NewWindow` | no unsaved edits | unsaved edits, a name in reserve | unsaved edits, no name |
|---|---|---|---|
| `true` | beside if a name is in reserve, else instead, said | beside | declined |
| absent | instead | beside, said | declined |
| `false` | instead | declined | declined |

- **Absent is this program's preference**, and the preference is the same window unless that would lose work.
- **`false` over unsaved edits is declined by name**: opening beside would contradict the entry, and replacing would
  destroy work. The sentence says to save or undo and follow the link again.
- The question is asked again when a password or a reader's answer lets the file in, since edits can be made meanwhile.
- A document held for §12.11.6's question about a file that has not opened yet is kept apart from the open ones. It
  used to stand in the table under the open document's name, so asking the question closed that document.

## Rejected

- *A dialogue*: the core has none to put up, every window would need its own, and a decline that names both ways out
  loses nothing. It can become a question later without moving the decision.

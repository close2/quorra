# 8069 — A reader places a note, replies to an annotation and sets a state on one

Session 2983. Status: **accepted and built** in `crates/pdf-model/src/view/comments.rs` (`ViewState::add_note`,
`add_reply`, `set_state`, `reply_refused`, `CommentState`, `ReplyRefusal`) and `viewer-core`'s `Edit::Note`,
`Edit::Reply` and `Edit::State`. Context: ADR 7991 (`doc/todo/33` §4, the plan), ADRs 4175, 7989 and 7990.
Clauses: ISO 32000-2 §7.5.6, §12.5.2 (Tables 166, 167), §12.5.6.2 (Table 172), §12.5.6.3 (Tables 174, 175),
§12.5.6.4, §12.5.6.14 (Table 186).

## The decision

The first three of the plan's five verbs, in its order, each an `Added` text annotation in the edit log, written
by the save as §7.5.6's update (new objects, the page's `/Annots` written again where it is), so the producer's
bytes stay byte for byte under what the person added. `pdf_syntax::Document` is not touched.

1. **A note** is §12.5.6.4's text annotation at a point: `/Rect` the icon's square hung from the point (the
   size `annotation::ICON_SIZE` draws every text icon at, a choice the clause leaves open), `/Name /Note`,
   `/Contents`, `/F 4` (`add_markup`'s choice), and Table 172's `/Popup`: a popup annotation whose Table 186
   `/Parent` is the note, at the rectangle `popup::window_beside` computes — the rule `own_window` already used
   for a note stating no popup, now one function, so the window a save writes is the one the page opened.
   A popup is Table 166's named exception to `/AP` and no markup annotation (Table 171), so the writer gives it
   neither an appearance nor Table 172's `/T`.
2. **A reply** has `/IRT` to the annotation answered and no `/RT` (its default `R`) and no `/Popup`, so
   §12.5.6.2's threading shows it in the thread's window. Its icon square is at the upper-left corner of what it
   answers: Table 172 places a reply on the same page and nowhere in particular on it, so this is a choice.
   Only a markup annotation with a `/Rect` on a page is answered; anything else is `ReplyRefusal`, said by the
   viewer before the log is touched.
3. **A state** is the reply of 2 with `/T`, `/StateModel` and `/State` — text strings, Table 175's type column —
   and no `/Contents`, since the clause asks for no text. The state names its model (`CommentState`), so the
   plan's `{ to, model, state }` became `{ to, state }`: Table 174 pairs each state with one model, and a second
   field could only disagree. "Additional state changes shall be made by adding text annotations in reply to
   the previous reply for a given user" decides what it answers: the end of this user's chain under the same
   model. With no author set the verb is refused, naming the preference (§12.5.6.3: "The T entry … shall
   specify the user").

All three are `Operation::Annotate` (Table 22 bit 6, Table 257 level 3's "annotation creation"), asked through
the existing policy place; none names an annotation for Table 167's bit 10, since none changes one.

`Edit::Note` takes a point in viewport pixels and the page under it, as `AttachHome::Page` does, rather than the
plan's `{ page, at }`: the viewer maps the point and records the page and the point in default user space.
`Command::Activate` of an annotation the session added now reads it through the additions, so a placed note
opens its window before a save as after one (ADR 7990's reading, which activation by object had not taken).

## Left in the plan

Delete and move (`doc/todo/33` §4, items 4 and 5) are not built; the plan states what each still needs.

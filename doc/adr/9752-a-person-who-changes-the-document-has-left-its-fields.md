# 9752 — A person who changes the document has left its fields

Session 3224. Status: **accepted**. Answers review 3212 (R02, R03). Amends ADR 9603; extends ADRs 3041 and 9751.
Clauses: ISO 32000-2 §12.6.4.4, §12.7.4.2, §12.7.5.3 (Table 231 bit 21), §12.7.5.4 (Table 233 bit 27).
Code: `TypedPaths::commit_all` in `crates/viewer-host/src/form.rs`; `leave_the_fields`, `open_the_next` and
`Showing::replaced_in_place` in `crates/viewer-host/src/native_window.rs`; `place_controls_afresh` in
`crates/viewer-gtk/src/confined/filling.rs`.

## Context

ADR 9603 left a path typed and not committed waiting in its own document. The control it was typed into is taken down
with the tab, and the one built on the way back has had nothing typed into it, so a person who came back and submitted
sent a path with no file behind it. The commit GTK sends for the control that went arrived when the other document was in
front, and named that document's field of the same name.

ADR 9603 also gave each file a `Sitting`, made where the host read the file. An embedded go-to shown in the same view
replaces the document from bytes the core already holds. No host reads anything, so the sitting stayed, and two copies
of one form shared their controls.

## Decision

1. **Changing the document leaves every field of the one in front.** Each field changed and not finished with is
   committed in its own document before another takes the front: by a tab, by the key for the next, by an answer about
   another document, or by a file a person chose. A file nobody can read is refused and said, and that typing is
   abandoned, as at any commit.
2. **This covers characters and choices as well as paths.** Table 233 bit 27 says of a field without it that "the new
   value is not committed until the user exits the field", and a person looking at another document has. One list holds
   all three, so the three windows cannot differ. A button is not on it: its click is whole in itself.
3. **A document that opens behind leaves nothing.** It gives the front back before anything is placed, and the typing
   goes on.
4. **GTK's controls speak only for the file they were placed for.** What one says later is dropped.
5. **A file the core put in the place of the one in front is another sitting,** with nothing typed. `Event::Opened` for
   the document in front with nothing offered by the host is how it is told.
6. **The confined window does the same for every file that takes its tab's place,** and gives up, and says, what was
   entered while that file was on its way.

7. **The commits run while the core and the window both have that document in front.** What a commit brings about — a
   repaint, a page change, a sentence — is shown on whatever is in front, and not all of it names its document. So they
   are sent before the window takes the other document's state, never queued behind it. No commit starts a print: a
   script's `print` is not run (ADR 3991), so a print standing is asked about once, before the fields are left.

## Consequences

A half-typed value whose script refuses it goes back to what the field showed when the tab is changed, as it does when
the keyboard leaves. A document that closes commits nothing: it goes with what was typed.
A second document that a page's own action opens in a window of its own arrives while the core already has it in front,
so nothing is committed then. The click that asked for it took the keyboard from the field first. An action no click
caused leaves the field listed with its document, and it is finished with the next time that document is left.

# 9175 — A file dropped on the confined window is refused by name

Session 3122. Status: **accepted, built** (`quorra-confined`'s `arguments::dropped` and its
`WindowEvent::DroppedFile` arm). Context: ADRs 1263, 1331, 4149; review 2473 finding W05; trap 5.

## The question

ADR 4149 makes a dropped file open in `quorra`, GTK and Qt through `open_chosen`, and refuses a
dropped address by name. `quorra-confined` holds one document, and a drop fell into its event
loop's catch-all: nothing opened and nothing was said. What should it answer — open the file in
place, or refuse it by name?

## The decision

**Refused by name.** The window holds one document and opens none beside it: its arguments refuse
a second path, its `ef` fragments and embedded documents are refused for the same reason (ADR 1331).
Opening in place is the answer only where the *document* asked for the file and the reader's level
let it, and the question said so first (ADR 1263); a drop asks no such question, and replacing what
is open — unsaved edits included — on a gesture that did not ask for it would be a loss the reader
never chose. So ADR 4149's rule runs first (`viewer_host::dropped_path`, whose sentence refuses a
path that is not absolute), and a file it would open is refused with a sentence naming it, that
this window holds one document, and that another window opens it. Both are said on the terminal,
as every note of this window is.

## Tests

`quorra-confined`'s `a_dropped_file_is_refused_by_name`: an absolute path is refused naming the
file and the one document, and a relative one with ADR 4149's sentence.

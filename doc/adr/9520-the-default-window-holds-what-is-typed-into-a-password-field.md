# 9520 — The default window holds what is typed into a password field

> **Amended by ADR 9603**: what is typed into a password field is parked with its document's tab, and put away
> when the tab changes.

Session 3165. Status: **accepted, built** (`viewer-ui`'s `typing/obscured.rs`). Context: review 2375
finding F13; ISO 32000-2 §12.7.5.3, Table 231 bits 14 and 24, Table 232 `/MaxLen`; supersedes ADR
0247's third amendment for `viewer-ui`; ADRs 0201, 0225.

## The question

`quorra` refused the keyboard to a password field. It reads a field's value back from the core
after every keystroke (ADR 0201), the core answers a password field with bullets, and the next value
sent would have been those bullets with a character added. Table 231 bit 14 asks for something
narrower: "Characters typed from the keyboard shall instead be echoed in some unreadable form". It
restricts the echo and says nothing against filling the field, so a sign-in form was unfillable in
the program's main window on no clause's authority.

## The decision

1. **The window holds the characters it sent**, for a password field only and while that field has
   the keyboard, in `viewer_core::Secret`, which counts itself when printed and clears its buffer
   when dropped. The GTK and Qt windows already do this: `GtkPasswordEntry` and `QLineEdit` in
   `Password` mode hold what was typed and are never written back into.
2. **The caret and the selection stay offsets into the echo**, since that is the string the core lays
   out, so `Query::Caret`, `Query::Offset` and `Query::FieldSelection` are asked as for any field. One
   bullet stands for one character, and an edit crosses by counting characters.
3. **A password this window did not type is one selection.** The file's own value, a value typed
   before the keyboard left, and a value the field took differently are bullets here and nothing else.
   The whole echo is selected, the next character replaces it and Backspace empties it.
4. **The echo's length is checked after every edit.** As many bullets as characters sent is the value
   sent. The count from before, where what was sent only added to its end, is a full field (bit 24) and
   leaves the value before. Anything else falls to point 3, said on the terminal.
5. **`/MaxLen` is held where the characters are typed**, as the toolkits' entries hold it. The field
   keeps a prefix, so a character typed into the middle of a full value would drop the last one, and
   an echo of the same length would not say so.
6. **Copy and cut are consumed and said**, and paste is taken. `--trace` prints how many characters
   an edit gave a field and not the characters, for every field, because the command does not say
   which field is a password.

## Its limit

A keystroke script that rejects or rewrites an edit and leaves as many characters as were sent is
not seen in the echo, so the next edit is of what was typed rather than of what the field holds. The
field still judges that edit by the same script. The toolkits' entries have the same limit.

## Not taken

**An edit that names a range, spliced by the core**, which would let a person edit a password the
file holds and would need no buffer. It is a new verb in `viewer-core`, the confined wire and the C
boundary, for a case the platform's own controls do not serve either.

**`quorra-confined`** still declines these fields, by its own rule in `quorra-confined/typing.rs`: its
document is in the worker, and its typing is one errand per key on a thread of its own (ADR 9086).

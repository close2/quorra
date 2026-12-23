# 9751 — A control the keyboard leaves commits its field, whatever its kind

Session 3224. Status: **accepted**. Answers review 3206 (W24, W25). Extends ADRs 1592, 2756 and 2816.
Clauses: ISO 32000-2 §12.6.3 (Table 197, `/Bl`), §12.7.5.3 (Table 231 bit 13), §12.7.5.4 (Table 233 bit 27).
Code: `commitControl`, `eventFilter` and `asPlainText` in `crates/viewer-qt/cpp/window.cpp`; `Left` in
`hosts/windows/Quorra.App/Controls.cs`.

## Context

A line edit says when a person has finished with it, and the Qt window listened to that. A multi-line field, a list and a
plain drop-down say nothing. A person who went from one of them to the find bar or a panel left the field uncommitted,
and its validation and the calculations that read it waited. Escape in a multi-line field kept the text. GTK does both.
The Windows window had the same gap, and its comment gave Qt as the reason.

The Qt window also wrote a multi-line value back on every update where the file ends its lines with carriage returns:
the editor spells each break a line feed, so the two never compared equal. The caret went to the start each time.

## Decision

1. **The keyboard leaving any placed control is its field's commit,** except where it goes to the control's own list or
   its own menu, from which it comes back. Qt does not always give a popup as the reason, so the popup that is up is
   asked whose child it is; GTK reports a drop-down left as its list opens, so there the list is asked for too.
2. **Escape abandons what was typed in a multi-line field** as in a line.
3. **A commit that finds the host in use waits until it is free, and names the control, not its index.** The index may be
   another field's by then. A control that is gone by then commits nothing.
4. **A value is compared in the editor's own spelling,** through the one function the notes' editor uses too. Where the
   text does differ, the caret stays where it was, or goes to the end of a shorter text.

## Consequences

The value keeps the breaks its file states until a person changes the text. Then the whole text is sent with line
feeds, as it was before.

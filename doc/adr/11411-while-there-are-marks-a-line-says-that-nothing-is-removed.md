# 11411 — While there are marks a line says that nothing is removed

Status: accepted, 2026-12-30. Builds point 2 of ADR 10954. Clauses: ISO 32000-2 §12.5.6.23. Code: `crates/viewer-host/src/blackout.rs`, `crates/viewer-host/src/message_line/about.rs`, `crates/viewer-host/src/unsaved.rs`.

## Decision

1. **The line stands as long as there is a mark**: *3 places are marked. Nothing is removed yet.* It counts along in its place and is one notice, not one for each mark.
2. **What the file brought is said apart and without a number**, since only the pages shown so far are known.
3. ***Take Them Out…* stands there pale until something can take them out**, and says why when it is pressed. A button that is missing would leave the person to believe that the marks are all there is.
4. **Its reason comes in front of whatever stands and goes by itself**, because it answers a press.
5. **A save asks once for the marks there are**, and again when there are others: what is under them stays in the file. The place of a copy waits with the question. In full screen, where no line stands, the save is made and
   the sentence goes to the terminal.
6. **Closing asks where this session marked something, saved or not**, in the question that asks about unsaved changes.

## Not chosen

- **Refusing to save.** Marks set today and looked through tomorrow are a use the clause names: "the user can see, move and redefine these annotations".
- **Asking at every save.** A question that comes each time is answered without being read.

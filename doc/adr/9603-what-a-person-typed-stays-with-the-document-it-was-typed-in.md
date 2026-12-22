# 9603 — What a person typed stays with the document it was typed in

Status: accepted. Session 3188. Amends ADR 9520 and ADR 3041. Answers review 3186's M02.
Clauses: ISO 32000-2 §12.7.4.2, §12.7.5.3. Code: `Showing` in `crates/viewer-host/src/native_window.rs` and in
`crates/viewer-ui/src/bin/quorra/app.rs`.

## Context

A field's fully qualified name is unique in its own document and says nothing about another's: two copies of
one form have the same names, over widgets with the same object numbers. Four windows held something typed by
that name, or by an object number, for the *window*:

- `quorra` kept the characters of the password field that had the keyboard, found again by the field's name. A
  person who typed half a password, changed the tab and typed one more letter into the same field of the second
  copy wrote the first document's characters there.
- GTK's, Qt's and the C ABI's windows kept the paths typed into file-select fields, so a commit in the second
  document read and attached the file typed into the first.
- GTK's window and the C ABI's rebuilt their controls only where the names and objects changed. A control for a
  password field holds the characters nowhere else in the window, so the second copy's field showed the first's,
  and the next key would have sent them.
- Qt's window and the C ABI's kept the free text annotation an editor was up on by its object number alone.

## Decision

1. **What is typed and not yet the core's travels with the tab.** `quorra`'s keyboard, password characters,
   open list and asked-for list are fields of its `Showing`; the native windows' typed paths are a field of
   `viewer_host`'s. `Documents` swaps the whole of it, and the compiler names a field left out.
2. **`quorra` puts the keyboard away when a tab goes back.** A person who changes the tab has left the field, so
   it is left as a press on the page leaves it. A document that opens *behind* takes the front and gives it back
   within one turn, and the typing in the front one goes on.
3. **A file's stay in a window has an identity, `Sitting`,** made new with every `Showing` and shared by no two.
   A window keeps it beside what it built and rebuilds where another is in front, so that a tab changed, a tab
   closed and a file that replaced another in its own tab are one rule and not three call sites.
4. **A free text accepted after another file took the front is refused and said,** as GTK's already was.

## Consequences

Changing the tab costs a rebuild of the page's controls even between two copies of one form. A path typed and
not committed waits in its own document and is committed there. The confined GTK window has one window for each
tab, so nothing crosses there between tabs; a link that replaces the file in one tab keeps the controls where
the names match, and that is left in the queue because another round holds those files.

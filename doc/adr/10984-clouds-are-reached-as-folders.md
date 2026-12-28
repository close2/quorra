# 10984 — Clouds are reached as folders

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** A side bar of the open dialogue lists OneDrive, SharePoint, Dropbox, Google Drive, Box; one signs in and works on the file there,
some with check-out [A-plans, X-editor, T-home]. It goes wrong when signing in fails, and when a save lands in a cloud by oversight.

**In ours.** The system's dialogue (`menu.rs:183`). Saving replaces the file only if it is still the one that was opened
(`crates/viewer-host/src/saving.rs:208`).

## Decision

**No connections of our own.** Each maker's cloud appears as a folder through its own program, or through the desktop on Linux, and the system's
dialogue shows it. Each connection built in would be an account, a key of ours, a library with a network, and a way for a document to leave by itself.
Two things are ours:

1. A file that a cloud program changed under an open window is noticed: **The file has changed. Show the new one / Keep mine**, and with our edits
   both are kept.
2. A file that is only a placeholder is fetched by the system at opening; the window says **Waiting for the file** rather than standing still.

**By system.** Placeholders on Windows and macOS; mounted places on GNOME and KDE.

**Beneath the window.** Watching one open file, by the host.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** One round.

## Not chosen

- One connection for the largest maker.
- Our own store.

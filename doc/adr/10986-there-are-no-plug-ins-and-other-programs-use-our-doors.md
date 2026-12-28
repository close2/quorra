# 10986 — There are no plug-ins, and other programs use our doors

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Acrobat, Foxit and PDF-XChange load plug-ins and sell a kit for making them; Power PDF has one too [F-editor, X-editor, T-home].
They are how a company's archive or a press's tools get into the window. It goes wrong when an old plug-in makes the program slow or lets it crash.

**In special tools.** sioyek lets a line in a text file join a key with a command of any program, given the file, the page and the selection
[Z-sioyek].

**In ours.** None. Doors exist: the command line, the C interface (`crates/viewer-ffi/`), the file system face (`crates/pdf-fuse/`), all 3462's.

## Decision

**No code of others inside our processes.** The renderer is locked because its input is hostile, and a plug-in would sit on the other side of that
wall with all rights. In its place:

1. **Own commands**: a name, a program, and what it is given, file, page or selected text. Set up by the person in the settings; a document can never
   name one. It stands in the menu under its name, and the first run asks.
2. The result is a file that we open, or text that we show.
3. Scripts over documents are the command line's.

**By system.** Starting a program differs little; a Flatpak needs the portal for it.

**Beneath the window.** The host starts it with a list of words and no shell, so that a file's name cannot become a command.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** One round.

## Not chosen

- Plug-ins as WebAssembly in a worker: safe, and an interface to be kept for ever for users nobody has met.
- Scripts by the user inside the viewer.

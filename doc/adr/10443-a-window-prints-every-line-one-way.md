# 10443 — A window prints every line one way, and nothing in it is obeyed

Status: accepted. Session 3379. Finding 3208-B07. Completes ADR 10413 for the windows. Builds on ADR 4040.

Code: `crates/viewer-host/src/terminal.rs`; `crates/viewer-host/tests/every_line_is_escaped.rs`.

## Context

A terminal obeys what it is sent, and OSC 52 writes the clipboard. ADR 4040 gave the tree one escape. ADR 10413 put the command line
programs, the mounts and `viewer-host`'s own prints through it. The three windows still printed several hundred lines raw, and which
of them carry a document's words cannot be told by looking: an error quotes a name, and a file's name is whoever's who made it.

## Decision

**No window decides line by line.** `viewer_host::say!` and `viewer_host::tell!` replace `eprintln!` and `println!` in `quorra`,
`quorra-confined`, `quorra-gtk` and `quorra-qt`. Each writes the whole line through `untrusted::said`: controls and bidirectional
controls become escapes, and a line ends at 4096 bytes. The programs' own words hold neither, so they are unchanged.

**A test reads the sources** of the windows, `viewer-host` and `viewer-confined` and refuses a raw print, a `write!` to either stream and a
`dbg!`. Every file is read whole but for the test modules written in it, and each statement is judged by itself. A short list of exceptions
gives each its reason.

**What a title bar or a tab shows goes the same way**: `documents::label` and `titled` escape a file's name and a document's `/Title`,
and each window composes its title through `terminal::line`. So do the sentences that a document cannot be opened, or has no pages.

## What it costs

- **Left raw**: `pdf-model`'s three traces that a developer turns on by an environment variable (`content/text/show.rs`) print a font's
  resource name as the document wrote it. Behind a confined worker the host escapes them; elsewhere it is three lines still to change.
- An error of several lines is printed on one, with `\n` where it broke. The exception is what the graphics stack logs, which keeps
  its lines and loses only its controls.
- `render-raster` prints what the graphics device reports, raw. Its words are the driver's, about shaders this program wrote; no
  string of a document reaches them. Escaping it would give a crate that names no sandbox a dependency on one.

# 10413 — A document's words are printed through one escape, in every host

Status: accepted. Session 3373. Review 3208 finding B10. Extends ADRs 4040 and 4392.

## Context

ADR 4040 gave a worker's words one escape, `pdf_sandbox::untrusted`. The words were a document's in other places too: a page's
resource name in a warning, a URL in a note, a name in a mount's log. Each host printed those as they came, so a file could
write an escape sequence to a terminal, forge a second line of a log, or fill either.

## Decision

`untrusted::said` makes a sentence safe and bounds it at `SENTENCE_BYTES`. `untrusted::lines` does it for a run of lines, which
keep their line feeds and tabs and whose length the caller bounds. **A host calls one of the two where it prints**, and a
sentence that quotes a document in the middle calls it on what it quotes. Calling it twice changes nothing.

| program | the place |
|---|---|
| `quorra-transform` | both routes: the broker's `OUT` and `ERR`, and the in-process world's `print` and `say` |
| `quorra-fuse`, `quorrafs-projected` | the sink every logged line goes through; the lines each program prints itself |
| the mounts' worker | its refusals, warnings and reasons, as `pdf_vfs::wire` reads them |
| `quorra-print` | every line of the report |
| `quorra-draw` | its warnings and its failure |
| every window (`viewer-host`) | the notes of a submission, a fetch, a remote or embedded document, media, a dropped name, an extracted file; every `trace:` line |
| the archive panel | every line of its worker |

A report as JSON is data for a program. JSON's own escapes are what it is written with.

## What is left, and where

These print or show a document's words and stand in files another round holds (3360). Each owes `said` at the place named.

- The GTK windows' titles: `viewer-gtk/src/host/window.rs`, `confined.rs`, `confined/tabs.rs`.
- `viewer-ui`'s titles, and the lines of `quorra` and `quorra-confined` that do not go through their `say!`.
- `viewer_host::documents`: the label of a document and the sentences of one that cannot be opened.
- `viewer-qt`'s and `viewer-gtk`'s programs, where they print an error of their own start.

A panic's message in `quorra-transform --in-process` is the runtime's own print and is not escaped.

## Consequences

A name with a control in it is shown with its escape, on every route alike. A name longer than a sentence is cut and ends `…`.

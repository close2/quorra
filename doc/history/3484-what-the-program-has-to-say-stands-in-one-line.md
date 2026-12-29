# 3484 — What the program has to say stands in one line above the page

2026-12-29, `pdf-viewer-lane3`, `round-3484` on `63ee74a59`. ADR 10759 built for Qt, GTK and the own-drawn window; the Windows window is next, over the C interface.

- **One model**, `viewer_host::message_line`: kinds, order, once for a document, eight seconds, the row, and the one list behind *Notices*. ADRs 11213 and 11214.
- **The facts are the core's** (`Viewer::facts`), the sentences the host's. Nothing is asked for before page one was shown; a test in each window.
- **Two small things.** *Hold a Thing* is *Move or Resize*. `quorra --scripts=on` says that it is no option of this program instead of looking for a file of that name.
- **Mended while looking at it.** *Saved.* waited unseen behind the form's line, so what was done now stands before it. The buttons of GTK's toast were white on white. Harmless repairs raised a line on nearly
  every document. GTK's test of the menu key met the menu of the test's step before and now closes it.
- **Second part: the early drawing of page one is used again.** The row had made it useless for forms and damaged files in GTK and the own-drawn window, and the page jumped by the row. The opening thread now
  settles the row first (ADR 11214, with the counts). The question whether there will be something to say cost 230 million instructions on ISO 32000-2 and costs a thousandth of that.

## Which kind each notice got

| what | kind | the line |
|---|---|---|
| a page, or the view, is slow to draw | to decide | *Page 3 is taking long to draw.*, with *Stop Drawing* |
| saved; done although the file asks that it is not | done | *Saved.*; *Done, though the file asks that it is not.* |
| the graphics device refused a page | done | *This page was too much for the graphics card and is drawn more slowly.* |
| the file did not open | may be wrong | *… could not be opened.* |
| signatures: confirmed, signer not confirmed, changed since, not decided, broken | may be wrong; confirmed: can be done | the worst of them, with the signer's name |
| the cross-reference table was made again; part of the file could not be read | may be wrong | *This file is damaged. …* |
| pages found by looking for them; no pages | may be wrong | *The pages of this file may stand in the wrong order.*; *This file has no pages, so there is nothing to show.* |
| a newer version, or a requirement not met | may be wrong | *This file asks for things this program does not know. …* |
| an XFA form that builds its pages | may be wrong | *This form was made for another program. …* |
| something of a page could not be drawn as stated | may be wrong | *Something on page 3 may not look as it was meant.* |
| not saved; not done, because the file asks so | may be wrong | *This was not saved.*; *This was not done, because the file asks that it is not.* |
| the helper for sound and film is missing | may be wrong | *A part of this program is missing, …* |
| restrictions | can be done | *Whoever made this file asks that it is not printed.* |
| fields | can be done | *This document has fields to fill in.* |
| files inside the document | can be done | *A file is attached to this document.*, or how many |
| small repairs of a page; what was copied; what a script, a sound, a print or a fetch said; saved attachments; counts of pages | *Notices* only | none |
| signatures still being checked; the archive's missing worker | the status line; its own dialogue, as before | none |

- **Left.** The C interface and Windows, and the confined windows, have no line yet. The own-drawn window keeps its card for a file that did not open and has one look and no dark one. Ctrl+S saves there while a field is typed into. The scrolling of its *Notices* card by keys has no test. A screen reader was not listened to: tests hold what each window tells the system.

**Gates.** On `63ee74a59` with this round's changes. `viewer-core`, `viewer-host`, `viewer-gtk`, `viewer-qt`, `viewer-ui`, `viewer-accessibility` and `viewer-ffi`: clippy with every target and warnings as
errors, rustdoc, the Windows lint and formatting, exit 0. Their tests under Xvfb, without those that need the graphics device: 3395 run, 3395 passed, 10 skipped. The documents' tests: 612 run, 611 passed;
the last found this record too long, and `records` passed once it was cut. The second part: clippy, rustdoc and the Windows lint again exit 0; 3300 tests of six crates run and passed,
`viewer-accessibility` being untouched; `launch_path`'s counted rows against the base, two outside their bands on both trees (Q2949). Not run: `turn_path`, and the tests that draw on the graphics device.

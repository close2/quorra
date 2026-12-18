# 8429 — The confined window draws free text and places a file through its worker

Session 3028. Status: **accepted and built**. Context: ADR 4148 (free text by a shared drag, typed
into a dialogue), ADR 4147 (attaching a file from the Edit menu, and no key for it), ADR 8397 (the
confined window's `e` over `Heard`), `doc/questions/A24` (the broker gives the renderer things).
Clauses: ISO 32000-2 §12.5.6.6, §12.5.6.15, §7.11.4. Held by `viewer-gtk`
`confined::tests::annotating`.

## What was missing

The confined GTK window bound no `t`, offered no way to attach a file, and gave every press to the
worker's page. `viewer_host::Annotating` already kept the whole gesture for the in-process windows
and asked an `Answering`, which `Heard` is; the pipe already carried `Edit::FreeText`,
`Edit::SetFreeText`, `Edit::Attach` with its bytes, and `Query::FreeTextAt`.

## The decision

- **The same gesture and the same dialogues.** `t` arms `Annotating`'s rectangle; outside `e`'s mode
  every pointer event is offered to it first, as in the in-process window. The editor and the file
  chooser are the in-process window's own, moved to two functions of `host::annotating` that both
  windows call.
- **`Query::FreeTextAt` is asked after the commands, and only where it can answer something.**
  `Batch::free_texts` carries the middle of a rectangle just drawn — the editor is put up when the
  exchange that drew it answers there, or `NO_FREE_TEXT` is said — and the pointer's point once this
  window has drawn a free text, since only an annotation this session made answers. With that on, a
  press whose point has not been asked waits for the answer, as ADR 8397's press does, and is played
  to the gesture or the page when it comes. A window that never drew one asks nothing more.
- **The file is read on this side.** The chooser is the broker's and `attaching::read_to_attach`
  reads under the in-process limit; the worker is given `Edit::Attach`'s bytes and never a path.
- **Where the attachment is asked for.** ADR 4147 binds no key to it, and this window has no menu
  bar, so the page's secondary press offers the Edit menu's two attach entries by their labels. A
  key across the shared table stays ADR 4141's question, not this one's.

## Left

Removing a file (`Files::Detach`) is not offered here: `attaching::detachable` asks a `Viewer`, and
the confined window lists the worker's files only in its panel.

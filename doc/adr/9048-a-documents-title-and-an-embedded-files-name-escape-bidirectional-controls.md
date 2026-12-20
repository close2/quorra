# 9048 — A document's title and an embedded file's name lose their bidirectional controls

Session 3106. Status: **accepted, built** (`viewer-host`'s `documents.rs`: `document_title`,
`caption`; `pdf-transform`'s `pattern.rs`: `sanitise`, which `viewer-host`'s `saving::file_name`
calls). Context: review 2501-I04; ADR 4040 (the hosts' escaped set).

## The question

ADR 4040 escapes general category `Cc` and Unicode's `Bidi_Control` characters in every sentence a
worker or a document puts in front of the reader. Two places kept the second half: a window title
made from `/Title` or `dc:title` (a U+202E reverses what the title bar shows at open, with no act by
the person), and a saved attachment's name (`invoice\u{202E}fdp.exe` shows as `invoiceexe.pdf`).

## The decision

- **Titles: the escape, through the one composer every window uses.** `document_title` and
  `caption` write their result through `untrusted::said` at `SENTENCE_BYTES`, so each character of
  the set shows as its escape (`\u{202e}`) wherever a window takes either.
- **File names: replaced, and said.** `sanitise` replaces the whole of ADR 4040's set with `_`, as it
  already replaced controls, and `file_name` says "characters no file name may hold became _". A
  file name is not a sentence, and an escape in one would be a name nobody typed.

## What it costs

A title in Hebrew or Arabic that carries a right-to-left mark shows the mark as an escape. That is
ADR 4040's price, paid here as it is paid in every sentence.

## Left

A file's *own* name on this machine (a window titled by the file when the document states no title)
is the person's filesystem's, not the document's, and is not escaped here; each window composes it
itself, and taking it is a change to every window.

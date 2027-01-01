# 11616 — A file whose type nobody stated is written as plain bytes

Status: accepted. Session 3548. Finding 3248-M07. Clauses: ISO 19005-4 section 6.9; ISO 32000-2 §7.11.4.1 (Table 44), §14.13.2.

PDF/A-4 asks each associated file's stream for its media type. §14.13.2 gives the general answer itself: where the type
is not known, "application/octet-stream" is to be used. So a file nobody described is not a file this program must ask about.

| mitigation | what is lost |
|---|---|
| the type the configuration's own list gives its extension | nothing |
| `application/octet-stream`, where nobody stated one | nothing: the file said nothing of it, and now says so |
| `application/octet-stream` over a word that is no media type (`/docx`) | the word. The report and the file's history name it |
| a type guessed from the bytes or the name | nothing, but it is this program's word as if it were the producer's |
| stop | the archive |

**Chosen.** `unlisted = "discard"` beside the list takes the second and the third. A media type that is one is never
replaced. A word longer than 256 bytes stays refused, since the history would not hold it. The guess is not built.

**Profiles.** `state-every-loss`, `no-data-loss` and `keep-everything` take it: each of them stopped a whole document
here to protect nothing. `refuse-any-loss` and `only-metadata-loss` are as they were, and the two that always converted are too.

Tests: `unstated_media_types`.

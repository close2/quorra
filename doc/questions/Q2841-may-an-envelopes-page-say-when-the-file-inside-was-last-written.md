# Q2841 — May an envelope's page say when the file inside was last written?

Source: round 3342, 2026-12-26, finding 3340-C04; ADRs 10022, 10225, 10287; A2750.
Status: **open** — answered when `A2841-may-an-envelopes-page-say-when-the-file-inside-was-last-written.md` exists beside this file. No
merge waits for it.

## The situation

An envelope is a PDF/A-4f file of one page around a file nobody could open. You agreed to it in A2750, as an option no shipped profile takes. Because
this program composes that page, `doc/scope-ratifications.md` bounds it: the page says the file's name, its size, its SHA-256 and why it was not
opened, "and nothing else". It has to come back to you if the page is to carry anything that is not computed from the file's bytes or its name.

The converter now also knows when the file was last written, because the file system says so. That is not in the bytes. Since this round the date
stands in the attachment's own entry, where the standard requires it and where a viewer's list of attachments can show it, and in the report. The page does not say it.

## What can be done, by what it costs

| | what the page says | the cost |
|---|---|---|
| 1 | one more line, "Last written: 2023-11-14, as its file system says" | the page carries one fact that nobody can check against the bytes; for a copy or a download it is the time of the copy |
| 2 | nothing about the date, as today | a person holding only the printed page does not see the date |

## The ask

1. **Way 2, as it is** (recommended). The page keeps to facts that can be proved from the file, and the date is one click away.
2. **Way 1.** The boundary in `doc/scope-ratifications.md` then names this one line beside the name, the size and the digest.

# 11340 — A file cut inside its last save says so

Status: accepted, 2026-12-30. Follows ADR [11337](11337-one-finding-is-one-sentence.md). Clauses: ISO 32000-2 §7.5.5, §7.5.6. Code: `pdf_signature::signature::ends_in_an_unfinished_save`.

## The question

A signature is added by an update at the end of the file. Where thirty bytes are lost there, the last `startxref` that is left is the one before the update. The file opened as it was before anybody signed, whole, and
nothing was said. That is the commonest way a signed file is cut off, and no signature is left to find it.

## Decision

Behind the last `startxref` of a file there is an offset and an end-of-file marker, and no object. **Where an object begins there, the last save was not finished**, and the line about a damaged file says it: *The end of
this file is missing. What was added to it last, such as a signature, is not shown.* The version before it is shown, as it was.

It is asked with the report on the document, after page one, and reads from the end of the file as far as the last `startxref`: 4 KiB in nearly every file. A file whose objects had to be looked for has read these too and is
told as mended.

## Not chosen

*Showing what can be found of the unfinished save*: nobody can say what else it would have changed.

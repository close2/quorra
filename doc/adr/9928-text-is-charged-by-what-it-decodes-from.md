# 9928 — Text a file supplies is charged by what it decodes from

Status: accepted. Session 3259. Review 3257 findings C01 and C02. Clauses: ISO 32000-2 §12.5.6.4, §12.7.4.4,
§12.7.8.3.

## Context

A forms data file's texts share an allowance of 16 MiB. A rich text value was charged by the length of the text that
came out. Its stream was decoded whole first, and a stream of markup with no words in it comes to nothing: such a
field was charged nothing, and a file could state it for every field.

A page's popup windows ask of each reply whether an attachment above it has words to show. The question decoded the
attachment's whole text, once for every reply.

## Decision

1. **What is charged is the bytes read or decoded, before anything is made of them,** where that is the larger. A
   decode is given what is left of the allowance as its bound, so the refusal comes before the memory.
2. The same holds of every other text and page the allowances cover: a field's `/RV` and its `/V` as a stream, the
   page names of templates, the content of a supplied page that is then refused, embedded files, and a file's scripts.
3. **Whether an annotation has words is asked once for each annotation of a page.** The answer is kept with the walk
   of that page's windows and goes with it.

## Consequences

The tests count: the bytes charged, the pages decoded, and the texts looked for. No clock is read. A stream with no
filter costs nothing to decode and is still charged for its bytes, since they are copied.

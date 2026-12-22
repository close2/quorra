# 9832 — A redacted page's own associated files stay and are named

Status: accepted. Session 3236. Review 3235 finding C09. Clauses: ISO 32000-2 §12.5.6.23, §14.13.4. Corrects ADR 9665's
first decision for a page.

## Context

ADR 9665 says that the `/AF` of a page the removal changed is not written, as for a form or an image. The code has never done
that: it writes a page's `/AF` and names each file in a warning. `doc/state-of-play.md` repeated the ADR.

## Decision

**The code stands, and this is the record of it.** A redaction takes part of a page and leaves the page. Its files are
associated with the whole of it, as a structure element's are, and nothing states which of them stands for the part removed.
ADR 9665 gives that reason for keeping and naming a structure element's; it holds for the page alike. A form or an image
whose marks were cut loses its files, as ADR 9665 has it.

## Consequences

A file that holds what was removed is still in the output, and the warning is what tells the reader so.

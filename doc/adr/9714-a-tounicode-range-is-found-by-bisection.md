# 9714 — A `/ToUnicode` range is found by bisection

Status: accepted. Session 3214. Review 3203 finding F06. Clauses: ISO 32000-2 §9.10.3. Extends ADR 5928.

## Context

A code was looked for among a map's ranges by walking all of them, up to 16 384 for each code a page shows, and a list was
allocated for each code. ADR 5928 had removed the same walk from the CID mapping.

## Decision

- **Ranges written in order are bisected as written.** One pass at the end of the parse finds out, and nothing is copied.
- **Others get an index**, built once by the routine ADR 5928 wrote, now shared as `cmap::first_to_hold`.
- **The answer is unchanged**: the shortest code length first where the length is not known, and in one length the first
  range the file states.

## Consequences

- At most fifteen comparisons a code and a length, counted by the test. A map of `n` ranges costs `n` comparisons more to
  load, and no memory unless its ranges are out of order.

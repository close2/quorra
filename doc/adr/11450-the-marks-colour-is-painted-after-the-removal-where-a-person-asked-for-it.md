# 11450 — The mark's colour is painted after the removal, where a person asked for it

Status: accepted, 2026-12-30. Builds point 3 of ADR 10954 inside the boundary `doc/scope-ratifications.md` draws for a redaction's fill. Clauses: ISO 32000-2 §12.5.6.23, Table 195. Code:
`crates/pdf-transform/src/redact/overlay.rs`, `crates/quorra-transform/src/bin/quorra-transform.rs`.

## Decision

1. **`Plan::BlackOut` is `Plan::Redact` with two things more**: the plain colour of each mark over its emptied place, and an account of what became of the marks (ADR 11452). `quorra-transform redact --black-out` is its
   command line, and the windows ask the worker for that. `redact` alone does what it did.
2. **The colour is painted after the content is gone**, over the same box the removal emptied, in the page's own content and under nothing. Taken away again, it uncovers an empty place.
3. **A mark that states no colour gets black here.** Table 195 leaves such a region transparent, and `redact` alone does. In the window a person saw every place turn black under the pointer before asking (ADR 11410
   point 4), and that is what is painted.
4. **No words are painted.** `/OverlayText` is named as left out, as before.

## Not chosen

- **Painting it in every redaction.** The boundary is that a person chose the fill at a window; a tool that runs alone writes no mark of its own.
- **A field in `RedactPlan`.** What the command promises and what a window adds would be one switch apart in every caller, and a caller that forgot it would paint.

# 10400 — A redaction reads the file with its chains straightened

Status: accepted, 2026-12-26. ISO 32000-2 §7.3.10, §12.5.6.23. Code: `crates/pdf-transform/src/redact/straight.rs`. Tests:
`crates/pdf-transform/tests/reference_chains.rs`.

## Context

A page may name an image, a form or a font through an object that is only a reference. The redaction refused a page whose image or form it met so. It decides by
object number which stream is written over, how many places draw it, and whether a copy may take the original's place. One comparison that forgets the
chain leaves in the file what was to go.

## Decision

**The chains are taken out before the redaction begins.** Every reference to a link is restated to the object at the end of its chain, and the links become
null. The result is a `Supplement` over the same file, so the source is not changed and every later step reads one document. The output of a chained file is
that of the same file written without chains, and the test compares the two.

A link the trailer names stays, and names the end itself. A reference whose chain leads to nothing stays as it is. A file with no chain gets no supplement.

ADR 10362 rejects straightening when a file is **opened**, for the cost to every open. A redaction reads every object already, to count what names it.

## Rejected

- **Following the chain at each comparison.** There are many, and the one forgotten is a leak that no refusal reports.

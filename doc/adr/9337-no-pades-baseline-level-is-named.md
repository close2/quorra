# 9337 — No PAdES baseline level is named, and why

Status: accepted. Session 3142. Answers review 2319's G13. Documents: ETSI EN 319 102-1 V1.4.1
clause 5.2.2.1 and Annex C; ETSI EN 319 142-1 (not held).

## Context

Nothing in `pdf-signature` or `viewer-core` names B-B, B-T, B-LT or B-LTA. The tree builds every
ingredient a level is made of — the signature timestamp, the document security store, the document
timestamp chain and what each covers — and says each, so nothing is mis-claimed; the reader is not
told which level the evidence reaches.

## Decision

No level is named now, on two grounds. **The validation standard does not ask it of format
checking**: EN 319 102-1 clause 5.2.2.1's NOTE says "This checking process does not include any
checks on conformance to a specific signature profile or a specific level of signature, like
XAdES-E-XL or PAdES-B-LTA", and places such checking in Signature Acceptance Validation (clause
5.2.8) only where a validation policy requires it. **The standard that defines the PAdES levels is
not held**: EN 319 142-1 is not in `doc/md`, and a level verdict that cited no clause would break
principle 5. What the tree builds is said by the ingredients' own sentences.

## Consequences

`doc/todo/77` section 2 carries the next step: fetch EN 319 142-1 by the todo's own recipe, read
clause 6's levels, and derive a `verdict::baseline` from evidence the tree already establishes.

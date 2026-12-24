# 9926 — A number tree's keys are the integers they spell

Status: accepted. Session 3259. Review 3260 finding C05. Clauses: ISO 32000-2 §7.3.3, §7.9.7, §12.4.2.

## Context

ADR 9716 reads a real number of integral value as the integer it spells where an entry asks for an integer. The
entries of dictionaries went through that reading and the keys of number trees did not, because `pdf_syntax::tree`
reads a tree without a document. A `/PageLabels` tree with keys written `0.0` and `2.0` labelled no page.

## Decision

**The tree reads its keys, and the pairs in `/Limits`, through the same `Object::as_integral`.** A key that spells no
integer is passed over, as before. The tree logs no repair for it: the module holds no document to log at, and the
callers that hold one are many. This is the difference from an entry read by `Document::integer_key`, and it is a loss
of a report and not of a value.

## Consequences

Page labels, the structure parent tree and every other number tree gain the reading together.

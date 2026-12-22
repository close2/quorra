# 9558 — A field tree is walked to its end

Status: accepted, amended by ADR 9598 (an array is remembered too). Session 3178. Review 3166 finding A13. Clauses: ISO 32000-2 §12.6.2,
§12.7.4.1; ISO 19005-2 and ISO 19005-4 sections 6.4.1, 6.4.3. Builds on ADRs 2154, 2448, 4393.

## Context

The converter's signature walks and the validator's field and action walks stopped at 32 levels and said nothing.
A forbidden action below that passed its row. §12.7.4.1: "An interactive PDF processor shall not limit the range
of inheritance for field dictionaries."

## Decision

**The `/Kids` trees and `/Next` chains are walked whole, each object once, on a stack of their own.** The set of
objects entered ends a cycle, so the depth bound protected only the thread's stack. The converter's check of its
output had no such set for the nodes it expanded: a node naming itself twice cost two to the depth.

**A climb up `/Parent` stops after 256 links and says so** (`pdf_syntax`'s `MAX_FIELD_DEPTH`, eight times the
deepest chain on this disk). It is made again from every field, so a chain as long as the file would cost its
square. Past it the validator records the cut `archive/field-parent-chain`, and the converter refuses by name,
because a field whose type is unknown may hold a signature. That limit is a departure from the clause's sentence,
reported and not silent.

**Left.** `pdf-signature`'s `MAX_FORM_DEPTH` has the same shape at 32 levels (another lane's file). The
converter's own walk of `/Next` (`actions.rs`) keeps 32 levels and refuses past them by name.

Tests: `deep_field_trees::` (three).

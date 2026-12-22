# 9597 — A remedy reads every place a requirement failed at

Status: accepted. Session 3184. Review 3168 findings R19, R20. Clauses: ISO 32000-2 §7.3.10, §8.4.5, §8.6.6.5, §12.6.4.11. Builds on ADR 2616.

## Context

A judgement carries a bounded sample of its findings for the report and the whole set of failed places beside it.
Several remedies read the sample. A file with more failures than the sample holds was refused as one whose places
could not all be named, or repaired in part and refused by the check of its output.

## Decision

**A remedy asks `places_failed`.** Those that read the sample no longer do: the undecodable streams, the
`DeviceN` colorants, both transfer function rows, both halftone rows, the JPEG 2000 streams, the font files and
their names, and a `supply` row's own objects. The refusal that existed only because the sample was short is gone.

**An action's `/S` is resolved before it is compared** when asking whether a hide action may clear a flag. §7.3.10
lets it be an indirect object. A type that cannot be read is taken as one that may clear, the answer that keeps
the annotation.

Tests: `every_place_failed::` (four), each over seventy places where the sample holds thirty-two.

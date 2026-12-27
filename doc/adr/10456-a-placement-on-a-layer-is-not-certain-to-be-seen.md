# 10456 — A placement on a layer is not certain to be seen

Status: accepted. Session 3380. Found by attacking ADR 10450. Clauses: ISO 32000-2 §8.11.3.2, §8.11.3.3, §12.5.6.23. Extends ADR 9964.
Code: `redact/kept.rs`, whose list has this among its lines (ADR 10538).

## Context

ADR 9964 names an original in the report unless a placement that the region misses is certain to show it whole. A placement inside a
marked-content sequence tagged `/OC`, or in a form with an `/OC`, counted as certain. The layer may be off. The picture that was marked then
stayed whole in the file, where the reader does not see it, and nothing was said.

## Decision

**Nothing in optional content is certain to be shown**, so the original is named. Whether the layer is on is not asked: it is the reader's
to change.

A tiling cell kept because another tile shows it is still kept. Both tiles are, as a rule, one painted path, on one layer together.

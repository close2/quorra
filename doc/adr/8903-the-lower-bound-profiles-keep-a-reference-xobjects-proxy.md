# 8903 — The two lower-bound profiles keep a reference XObject's proxy

Status: accepted. Session 3088. Extends ADR 1285's second decision to `doc/profiles/as-shown.toml` and
`doc/profiles/as-if-printed.toml`. Clauses: ISO 19005-2 section 6.2.9.2 and ISO 19005-4 section 6.2.8.2
(paraphrased: a conforming file holds no reference XObject); ISO 32000-2 §8.10.4.1.

## Context

ADR 1285 built `preserve` at `graphics/no-reference-xobjects`: the `Ref` entry goes, the form stays with the producer's
bytes, and the report names the file and page Table 95 named. `keep-everything`, `no-data-loss` and `state-every-loss`
answer the site with it. The two lower-bound profiles stated no row, so the site took their `stop`, and veraPDF's
`6-2-9-2-t01-fail-a` (2b) and `6-2-8-2-t01-fail-a` (4) were refused under both by this row alone. No ADR argued the
omission, and `doc/todo/72` section 4 listed the site among those whose remedy is owed.

## Decision

**`as-shown` and `as-if-printed` answer the site with `preserve`.** §8.10.4.1:

> This form XObject shall serve as a proxy that should be processed by a PDF processor when the referenced content is
> not available.

Each profile's yardstick is what this viewer would have drawn: at rest in its window, or on paper. A host supplies no
referenced file by default (ADR 1101), so both draw the proxy, and the output draws the same proxy from the same bytes.
What goes is a pointer to another file that neither drawing followed. A profile is a lower bound on what may be lost
(ADR 1942), and `keep-everything`, which loses least, already accepts this answer.

## Consequences

- The loss is the one ADR 1285 names: a reader that *could* reach the referenced file now draws the proxy too. A host
  that supplies referenced files and wants them archived writes its own configuration, with `stop` at the site.
- `REFERENCE_XOBJECT_NOT_PROXIED`'s sentence lists the five profiles that answer the site.
- Test: `both_lower_bound_profiles_keep_a_reference_xobjects_proxy` (`tests/archive.rs`). The corpus verdicts are
  `doc/history/3088`'s.

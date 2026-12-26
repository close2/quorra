# 10384 — A signature a later revision took out stays in the report

Status: accepted. Session 3363. Finding 3362-C16. Clauses: ISO 32000-2 §7.5.6, §12.8.1, §12.8.2.2.2. Extends ADRs 4058 and 4063 from
`/UR3` to every signature.

## Context

The report lists the signatures of the current form and of the current `/Perms`. An update that writes the catalog without both left a
certified document that says it carries no signature. The bytes the author signed were all still in the file.

## Decision

`signature::earlier_signatures` walks the revisions once and gives each signature an earlier form or `/DocMDP` names and the current
file does not. `viewer-core` lists them last, compares each with the revision it signed as it does every other, and says that a later
revision took it out. The view of a signed revision lists them in the same order.

The walk reads at most 262 144 fields over all revisions, a signature counted as sixteen. Past it, the report says that one may be
missing.

## Not chosen

*Ranking the removal by itself.* What the update did to the catalog is ranked against the certification's level already, now that there
is a certification to rank it against.

## Consequences

A field signed again shows its earlier signature too: `MOZILLA-295474-8.pdf` holds a field signed three times in turn. A person who cleared a
signature and signed again is told of both, which is what the file holds.

`viewer-host/src/native_window.rs` says "this document carries no signature" from its own list and was held by another round; it should
ask the same function.

Tests: `viewer-core`'s `notes::tests::a_certification_an_update_took_out_is_still_reported_and_ranked`.

# 9922 — An outline of a stand-in face is a loss of its own

Status: accepted, 2026-12-24; built in `crates/pdf-archive-convert/src/decision.rs`, `redrawn.rs` and
`doc/profiles/`.
Context: ADRs 9901, 9903, 4942; `doc/questions/A837`.

## The question

A file that embeds no program, or one nothing can read, is shown with another face. A font redrawn
from what the window drew then holds that face's shapes. Is this the loss `program-redrawn`, which
`no-data-loss` takes because no shape goes?

## Decision

No. The shapes a reader of the archive sees are the program's data, and here they are not the
producer's: whoever holds the named font sees other letters than the archive's. That is
`stand-in-outlines`, a loss of the row `fonts/font-programs-embedded`, asked beside `program-redrawn`.

| profile | answer | why |
|---|---|---|
| `as-shown` | `discard:stand-in-outlines` | the window showed this face, and the archive shows the window |
| `at-least-a-scan` | taken with the row's `discard` | the text stays text |
| `state-every-loss` | taken and stated | every loss is |
| `no-data-loss` | stop | the owner's words promise that no information is lost and do not say whose shapes count; the stricter reading refuses |
| `keep-everything`, `only-metadata-loss`, `refuse-any-loss` | stop | the redrawing is not taken at all |

The owner's words did not decide `no-data-loss`. An operator who reads them the other way adds
`discard:stand-in-outlines` to that row. The losses `same-kind-substitute` and `machine-face` stay
what they are: a face embedded whole, with its hints and under its own name.

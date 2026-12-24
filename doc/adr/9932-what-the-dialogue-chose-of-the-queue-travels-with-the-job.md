# 9932 — What the dialogue chose of the queue travels with the job

Status: accepted. Session 3259. Finding 3205-S05. Clauses: RFC 8011 §5.2.

## Context

The print dialogues offer what the queue offers: the output bin, the paper type, the quality, cover sheets, stapling,
the hour to print at. ADR 9680 carried the paper, its tray and its scaling; the rest was
dropped without a word, so a person who chose cover sheets got none.

## Decision

**Each option the dialogue names goes to the printer as the attribute it is,** beside what the route states itself.
`PrintOption` is a name and its values, typed as RFC 8011 types them. The names the route already states (copies,
sides, paper, tray, page ranges and the like) are on a list and are not sent twice.

GTK gives most of them under the `cups-` prefix. It gives the cover sheets and the time in settings of its own, which
are turned into `job-sheets` and `job-hold-until`. "On hold" is `indefinite`. An hour that GTK states and CUPS has no
form for refuses the job, with a sentence: printing at once is not what was asked.

## Consequences

ADR 9680's sentence about these options no longer holds. The queue is the judge of a value it does not know. How GTK
writes the cover sheets was read from the library and not seen on a queue that has them.

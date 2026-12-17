# 8269 — A print job ends on the reason it was stopped for, and a page that cannot be drawn stops it

Session 3008. Status: **accepted**, built in `crates/viewer-gtk/src/host/printing.rs` (`Spooling::stop_on`,
`stopped_at`, `the_job_ends_on`, the `Ending` cell) and `crates/viewer-gtk/src/confined/printing.rs`. Context: ADRs
1203, 4797, 5261. Answers review 2393's H01 and H02. Tests: `viewer-gtk` `host::printing::ending_tests::*`.

## Context

GTK answers a job cancelled from `begin-print` or `draw-page` as `Cancel`, the same answer as the person's own Cancel.
Table 22 bit 12's refused file destination was said and then overwritten by "printing cancelled" (H01). A page that
could not be drawn or painted was said, GTK spooled a blank sheet in its place, and the window ended on "the print
job was sent" (H02).

## Decision

1. One cell (`Ending`) is shared by the operation's closures. Whatever stops a job for a reason writes the sentence it
   ends on there; `the_job_ends_on` says that sentence whatever `run` answered, and says "printing cancelled" only
   for a job nothing stopped.
2. A page that cannot be drawn, cannot be painted, or has no print page **stops the job**: it is cancelled before its
   deferred page is finished, so GTK spools none of it (ADR 5261), and the job ends on "printing stopped and nothing
   was sent: <the page's reason>". Going on would hand the person a printout that is not the document — a white
   sheet where the producer's marks were — which is the silent failure principle 1 forbids. It is the same ending a
   job refused by its losses has (ADR 4797).

## Consequences

A job with one undrawable page prints nothing; the reason names the page, so the person can print around it with the
dialogue's range. viewer-qt's print path was not read for the same shape (review 2393 H02's remainder).

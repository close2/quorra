# 8008 — A form run is charged every slice it polled, and a caught refusal keeps the count

Session 2975. Status: **accepted**. Finding 2487-H05. Context: ADR 2545 (a form run's steps are charged to its
activation). Clause: XFA 3.3 page 380.

## Decision

`FormRealm::evaluate` counted a slice (`SLICE`, 4 096 cost units) only on `Poll::Pending`, so a run that
finished inside its first slice reported 0 steps and every run under-reported by up to a slice; and a run whose
script caught a refusal reported 0 whatever it spent. An activation of many short calculations drew nothing
from its step budget.

Every poll is now charged a whole slice, the last as well: Boa says only that a slice ran out, never how much
of the last one was used, so the count is rounded up rather than down to nothing. A run that **finished** (or
threw, or was ended by an enqueued job's failure) is charged at most what it was handed — finishing is the
proof it stayed inside it — so a short run handed fewer than a slice never reads as over its budget. A caught
refusal reports the evaluation's count.

## Cost

An activation's steps are drawn down a slice per short run, so a form of many short calculations reaches its
step ceiling sooner than before, which is the budget doing what page 380 asks. Test:
`every_run_reports_the_steps_it_spent`.

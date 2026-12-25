Status: complete
Given: 2026-12-25, in conversation — transcribed by the round
Owes: amend A1203's prefetch conditions within its existing bounds (one page, one thread, inside the memo budget, never before page one's frame, evicting nothing): (1) do not cancel an in-flight read-ahead on commands that leave its page wanted (pointer move, scroll toward it, selection, non-mutating keys), still cancelling on commands that make it unwanted or stale; (2) during a scroll, allow starting the read-ahead of the next page in the direction of travel without waiting for idle, measured with a counted row over a scripted continuous scroll (acting round)

> q2806 agreed

Reading: adopts Q2806's recommendation, quoted and attributed: *"Yes to both, inside the bounds A1203 already set: one page, one thread, inside the memo's budget, never before page one's frame, evicting nothing."*

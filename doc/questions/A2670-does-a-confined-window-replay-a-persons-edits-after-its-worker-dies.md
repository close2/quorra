Status: complete
Given: 2026-12-22, in conversation — transcribed by the round
Owes: keep a bounded copy of the user's editing commands since the last save in the confined window host and replay them once to the replacement worker after a worker crash (stopping on a second crash during replay and naming edits not restored, including document-script edits), closing review 3170 finding C06 (acting round)

> Q2670: agreed

Reading: adopts Q2670's recommendation, quoted and attributed: *"The window keeps them and sends them again"* (option 1) — replaying the host's bounded post-save command list once when a new worker reopens the file, halting on a second crash to prevent loops, and reporting non-replayed script edits as lost.

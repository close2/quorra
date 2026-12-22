Status: complete
Given: 2026-12-22, in conversation — transcribed by the round
Owes: remove a damaged font program whose font is selected (`Tf`) and never shown under a new loss `unshown-damaged-program` (`discard` under `as-if-printed`, `as-shown` and `state-every-loss`; `stop` under `refuse-any-loss`, `only-metadata-loss`, `no-data-loss` and `keep-everything`), recorded in `xmpMM:History` per ADR 9278, and check veraPDF on the first converted output (acting round)

> Q2637: agreed

Reading: adopts Q2637's recommendation, quoted and attributed: *"Option 1 under `as-if-printed`, `as-shown` and `state-every-loss`, `stop` under every other profile"* — removing `/FontFile2` at the new loss `unshown-damaged-program` while keeping the font dictionary, widths, and content stream untouched, and naming the rewrite, clauses, objects, and damage in `xmpMM:History` per ADR 9278.

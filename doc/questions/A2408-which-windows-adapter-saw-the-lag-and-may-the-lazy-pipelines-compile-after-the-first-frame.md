Status: complete
Given: 2026-12-14, in conversation — transcribed by the round
Owes: build ADR 7462 warm-up compilation of page-lane lazy pipelines after the first frame, and ship dxcompiler.dll + dxil.dll beside quorra.exe on Windows if helpful after measurement

> Q2408: machine: it was a modern company notebook. this was the notebook where the Vulkan driver had a bug. It now starts, so we did something there. the first page is acceptable.. it's turning to page 2 or then page 3 which takes some time. 
> 2) yes, why not?
> 3) yes, why not?

Reading:
1. Machine/symptom: seen on a modern company notebook (the same Windows notebook that previously hit the Vulkan driver bug and now starts via the fallback/fix). The first page is acceptable; turning to page 2 or page 3 is what lags (matching lazy first-use pipeline compilation when a later page introduces a new primitive kind). Note: keeping `user1` logged in on the project's test notebook was not explicitly addressed.
2. Yes — compile the page lane's lazy pipelines (lines, images, shadings, soft-mask reduction) on the warm-up thread after the first frame has been shown (`ADR 7462`).
3. Yes — shipping `dxcompiler.dll` (with `dxil.dll`) beside `quorra.exe` on Windows is approved (re-evaluate whether it is still needed after #2 is built and measured).

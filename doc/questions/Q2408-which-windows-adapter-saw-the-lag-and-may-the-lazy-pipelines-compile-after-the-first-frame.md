# Q2408 — Which Windows adapter saw the lag, and may the lazy pipelines compile after the first frame?

Source: round 2907; ADRs 7461 to 7463.
Status: **open** — answered when `A2408-which-windows-adapter-saw-the-lag-and-may-the-lazy-pipelines-compile-after-the-first-frame.md` exists beside this file.

## What the round found

On the project's notebook, whose only adapter is WARP, the first frame that needs an image, a stroked
line or a shading compiles its pipeline inside itself for 0.5, 1.1 and 1.2 s, and every later page of
that kind costs 20 to 40 ms. The Linux adapters cost under 50 ms for the same compile. That is a
mechanism that fits "a noticeable lag for some documents, only on Windows", shown on one adapter.

## The three asks

1. **Which machine and adapter did you see the lag on, and may the notebook stay logged in?** The
   notebook has no interactive session, so no windowed turn could be timed; and if your machine has a
   hardware adapter, the compile there costs something else. *Recommendation:* tell us the adapter
   (the window title or `--trace` names it), and leave `user1` logged in on the notebook.
2. **May the page lane's lazy pipelines (lines, images, shadings, soft-mask reduction) compile on the
   warm-up thread after the first frame has been shown?** The tree already does this for the compute
   lane (`LaneCue::FrameCompleted`); `CLAUDE.md` principle 2's rule is about the launch path. *Recommendation:
   yes*, with ADR 7462's gate. Option 3 there, a first frame drawn without the uncompiled kind,
   is a different thing and is not asked.
3. **May a `dxcompiler.dll` (with `dxil.dll`) be shipped beside `quorra.exe` on Windows?** It cuts
   the same first-use frame by a half to two thirds on this adapter and is a native library in the
   host that compiles our own shaders. *Recommendation:* ask after 2 is built and measured; if the
   compile is gone from the first frame, it buys little.

## Meanwhile

Nothing waits. The build of ADR 7462 is the next perf round once 1 and 2 are answered.

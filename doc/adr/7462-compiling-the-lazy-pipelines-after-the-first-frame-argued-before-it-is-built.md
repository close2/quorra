# 7462 — Compiling the lazy pipelines after the first frame, argued before it is built

**Amended by ADR 7493 (session 2911): option 1 is accepted and built.** The owner's A2408: "yes, why
not?" to compiling the lazy pipelines after the first frame, and to shipping `dxcompiler.dll` and
`dxil.dll`, re-evaluated once option 1 is built and measured (ADRs 7494, 7495).

Session 2907, a measure round. Status: **accepted (option 1), by A2408; built by ADR 7493**. Rows: none. Context: ADR 7461 (the measurement), ADRs 0013, 0018, 1929; `CLAUDE.md`
principle 2 (*Nothing eager*, *Nothing on the launch path waits for warmth*);
`raster-gpu/src/pipeline/warm.rs`.

## What the measurement asks for

On the one adapter measured, the first frame needing `LineOver`, `ImageOver` or `ShadedOver`
compiles it inside the frame for 1.1, 0.49 and 1.2 s. Each is paid once per device and target
format, and the device is the window's own for as long as it lives, so the lag is the **first**
page of each kind and none after it. The remedy is to move that work off the frame that needs it,
not to make the draw cheaper.

## The mechanism the tree already has

`PipelineStore::spawn_warm_up` starts a thread that compiles the warm set while the first page is
read, and for the compute lane it already waits for a *cue* (`LaneCue::FrameCompleted`) and only
then compiles (`warm_compute_lane`). The cue is the precedent: **work that the first frame does
not need starts after the first frame has been shown**, on a thread nobody waits on, and the device
joins the thread on drop (ADR 0018). The rule in principle 2 is about the launch path; a compile
that begins after the first present is off it, and the first frame does not wait for it. The same
thread, the same cue, three more kinds (and `Reduce`, 23 ms): **no new thread, no new state
machine**.

## Four options, priced

1. **Compile `LineOver`, `ImageOver`, `ShadedOver` and `Reduce` after the first frame, in the page
   lane's target format.** About 2.9 s of one thread's time on WARP (ADR 7461's table), the notebook
   having two cores; on a hardware adapter an unknown, probably far smaller figure. A turn made
   while it runs competes for the CPU and, where a kind is wanted before it is built, waits for the
   same lock (`PipelineStore::get`) for at most the remainder of that one compile. *Cost:* a
   background burst for every session, whether or not its documents hold an image; *gain:* the first
   image or ruled page is a 20 to 40 ms turn, once the burst is over (about 3 s).
2. **Compile by use, but ahead of it: when the interpreter's display list holds an image, a stroke
   or a shading, start that kind's compile as the list is handed over, before the frame is drawn.**
   The list is built before the frame by a margin the page's own interpretation sets (2 to 20 ms),
   which hides none of 0.5 s. It helps only the turn after next if the viewer reads ahead. Rejected
   as the sole remedy; useful to order option 1's queue.
3. **Draw the first frame without the uncompiled kind and finish it a frame later.** The text
   lands; the images and lines arrive about 0.5 to 1.2 s after. The viewer already does this for
   a stand-in over a retained page (`approximated, over a retained page`), so the shape exists, but
   a frame that draws a page *incompletely* is a statement about what the page looks like and needs
   the owner's word (Q2408's second ask) and a design: out of this ADR.
4. **Cut the compiler's cost.** ADR 7461's experiment: wgpu's `Auto` takes a `dxcompiler.dll` on
   `PATH`, and the frames fall by a half to two thirds. A shipped `dxcompiler.dll` (and `dxil.dll`,
   which signs the output) is a native library in the host, loaded to compile this program's own
   WGSL and never a document's bytes, and its licence and update burden are for the owner
   (principle 3 on C dependencies; Q2408's third ask). It composes with option 1: both together are
   the smallest cost a first use can have on this adapter. A pipeline cache blob is not an option
   here: ADR 0013 declined it for `unsafe_code`, and nothing in this round shows wgpu 30 accepts
   one on DX12.

## The measure a build must take

The gate is the probe of ADR 7463 run on a Windows adapter and on the Linux software one: the
`pipeline compile (first use)` phase of the first image, line and shading frame, before and after,
with the number of turns that overlapped the background burst and their wall time. A burst that
adds to a turn the figure of the compile it replaces is no gain (principle 2: latency, not
throughput). `doc/checks/turn-path.toml` has no row for any of this, because `frame_budget`'s
warm-up page compiles `LineOver` and an image page's cost sits in `elsewhere`; the build adds a row
that starts from a device which has drawn nothing but a text page.

## What this does not decide

Which kinds the burst includes on a machine whose compile is cheap (a hardware adapter would
rather skip it); whether the burst yields to a turn in flight; whether a document the reader has
not yet scrolled to may open the question sooner (option 2's use).

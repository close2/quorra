# 6879 — A pipeline compile holds up only the asks for that pipeline

Session 2834. Status: **accepted**. Context: review 2327 finding H05; CLAUDE.md principle 2 ("Nothing
on the launch path waits for warmth"); ADRs 0018, 0042, 1558, 1929, 1962, 2354;
`raster/doc/answer-nonblocking-render.md`.

## Context

`PipelineStore` held one mutex over its layouts, modules, pipelines and refusals, and held it
through every compile. The warm-up thread compiles through the same `get`. So a frame, or a
presenter on the event thread, that needed a pipeline already built, or only a bind-group layout,
waited for whatever unrelated pipeline the warm thread was compiling. The design note chose the one
lock to stop a double compile and did not consider this case.

## Decision

**One slot per `(Kind, format)`, an `Arc<OnceLock<Result<Arc<RenderPipeline>, PipelineProblem>>>`,
in a table whose lock is held only to find or add a slot.** The compile runs in the slot's
`get_or_init`, so a second ask for the same pipeline waits in that slot and nothing is compiled
twice. Every other ask goes past. The layouts and the parsed modules are `OnceLock`s of their own:
a layout ask never waits for a module parse, and a compile that arrives during the parse waits for
it, because every compile needs the modules. A refusal is the slot's `Err`, kept as ADR 1929 keeps
it. The generated shaders of ADR 0053 keep a map under a lock of their own (`FunctionTables`), so a
generated compile holds up only other generated asks. Per-key cells there are left undone, because
`forget_program` walks those maps.

**`get` reports `Some(duration)` when the call compiled, or when it waited in the slot for another
thread's compile of that pipeline.** That is the contract `compute_lane` already has. Before this
change, a frame that waited behind the warm thread's compile of its own pipeline found it cached
and named nothing, so the wait was invisible in its phases.

## Evidence

`a_compile_holds_up_no_ask_for_another_pipeline` stops one compile part-way through a test hook.
While it is stopped, it asks for a built pipeline, for a layout, and for a third pipeline's compile.
Planted back (the table lock held across the compile), the test fails by patience after 30 s.
`a_second_ask_for_a_pipeline_being_compiled_waits_and_compiles_nothing` is the other half: the
second ask for the stopped pipeline does not answer while the compile is unfinished, and the
pipeline is compiled once.

**The clock figure did not settle.** An ABBA of a fresh device's first frame was run on RADV under
`walk.lock` at load 22 to 33, 12 processes per arm per block, with the shader cache warm and with it
emptied. The frame needs a warm-set pipeline and one outside the set. Warm-cache first frame:
medians 26.3 and 24.8 ms before the change, 26.8 and 28.4 after. Cold-cache medians: 158.5 and
129.1 before, 75.1 and 166.0 after. Bring-up does not change by construction (`PipelineStore::new`
is the same) and read within its noise. The change is taken for the rule it restores, not for a
measured gain.

# 7711 — A test display is not reset between clients

Session 2938. Status: **accepted**, in `.github/workflows/ci.yml` and `doc/environment.md`.
Context: round 2933's run (`viewer-gtk confined::tests::files::a_remote_go_to_opens_the_named_file_through_this_side`,
SIGSEGV after "Failed to initialize GTK"); ADR 2214; `CLAUDE.md` principle 1 (a flake is a defect).

## Context

Under `xvfb-run -a cargo nextest run … -j 8`, one viewer-gtk test failed 0.23 s in: `gtk_init_check`
could not open the display, `#[gtk4::test]`'s initialising thread panicked, and the test, on no
display, crashed in GTK. Alone it passed three times of three. Nothing in the test is shared with
another process (its files are named for it), and its failure comes before its first line runs, so
the class is the display, not the test.

## The cause

`xvfb-run` starts Xvfb with its default arguments, and an X server resets when its last client
disconnects. A client that connects during the reset fails. Measured on this machine, eight
pinned busy loops beside each run:

- eight loops of `xdpyinfo` for 60 s: 116 of 5 009 connections failed under the default server,
  0 of 31 743 under `-noreset`;
- the named test in two loops beside four loops of `xdpyinfo` (a run's other short clients), two
  95 s runs each: 1 of 358 runs failed with "Failed to initialize GTK" under the default server,
  0 of 319 under `-noreset`.

A workspace run interleaves GTK test processes with thousands that open no display, so the
display often has no client, and a test that starts then meets a reset.

## Decision

Every test suite run under `xvfb-run` passes `-s "-screen 0 1280x1024x24 -noreset"` (the screen
restated because `-s` replaces `xvfb-run`'s default arguments): CI's viewer-gtk and viewer-ui
steps, and the rounds' `final.sh`, whose template is outside the tree. `doc/environment.md`
says so. A single-client run (`tools/batch.sh`'s raster examples) meets no reset and is left as
it is.

## Consequences

The test is unchanged: it was never the defect. Not guarded by a gate: a new `xvfb-run` step
without the flag fails no check, which is left in the record. Found beside it, not this decision's:
`confined::tests::pressing::a_press_on_a_control_runs_the_widget_s_down_action_through_the_worker`
asserted `held.is_empty()` and failed once in three loaded runs of the confined tests.

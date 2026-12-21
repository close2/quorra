# 9352 — The sound helper is looked for on the opening thread

Session 3144. Status: **accepted** (2026-12-21). Answers review 2309's P07 (audit queue Q064). Code:
`crates/viewer-ui/src/bin/quorra.rs` (`main`'s opening closure, `Opened`),
`crates/viewer-ui/src/bin/quorra/app.rs` (`App::hearing`), `crates/viewer-ui/src/bin/quorra/window.rs`
(`take_the_opening`), `crates/viewer-ui/src/bin/quorra/dispatch.rs` (`media`).

## The question

`main` asked `Hearing::of_a_playing_window` (ADR 3417) before it started the opening thread: an
environment read, `current_exe` and up to three file lookups, serial in front of the open, which is
half the launch's critical path. Page one does not need the answer; the core needs it before a
document is in it, because `Command::PlaysHere` and `Command::ShowsVideoHere` decide how a clip is
judged.

## The decision

The opening thread looks first, builds the `Policies` the open is told with, and hands the
`Hearing` back beside the viewer and the events (`Opened`). The window holds `Option<Hearing>`:
`None` until it joins that thread, then the thread's answer, so the core and the window cannot
disagree about the helper. Where no opening handed one back — the opening thread fell over — the
first sound asks for itself, as the window that plays sounds always did.

## What it costs

The opening thread starts those few microseconds later, beside the window's event loop rather
than in front of it. The window's type for the opening carries a third member.

## Reopening

A host that must know the helper before the open (none does), or a lookup that grows past a few
system calls.

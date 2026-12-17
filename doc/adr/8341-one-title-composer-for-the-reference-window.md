# 8341 — One title composer for the reference window, carrying every state

Session 3017. Status: **accepted**, built in `crates/viewer-ui/src/bin/quorra/title.rs` (`composed`, `lane`, `landed`),
`app.rs` (`retitle`, `said_about_the_drawing`), `surface/device_adoption.rs` (`adopt`) and `quorra-confined/window.rs`
(`retitle`). Answers review 2394's U01,
U02 and U03. Tests: `viewer-ui` bin `quorra` `title::tests::*`.

## Context

`quorra` wrote its title in two functions. `retitle` carried the unsaved mark, Table 147's `/DisplayDocTitle` name and
the drawing notes; `retitle_incomplete` carried the count of what the pages on screen could not draw, and with it ADR
2290's declined pages, but not the mark and not the `/DisplayDocTitle` name. Whichever ran last was the title (U01).
A window that fell to the processor's surface, because no device came up or none could be grounded, said so on
standard error only, where the toolkit windows title it with `NO_DEVICE_TITLE` (ADR 3984) (U02). A frame neither lane
drew, `Landed::refused`, was titled "drawn on the processor" (U03). CLAUDE.md principle 2 has such frames "said out
loud in the title and on the terminal" (ADR 1831, `doc/questions/A393`).

## Decision

One composer, `title::composed`, which `App::retitle` calls with every piece: mark, `named()`, caption, the drawing
notes, and `Query::Reports`' count, asked at each write. `retitle_incomplete` is gone; its two callers call `retitle`.
The drawing notes take `title::lane`: a window whose surface is `Surface::Processor` says `NO_DEVICE_TITLE`, whether
it lacks a device by failure or by `--cpu` — the toolkit windows' rule, since the sentence is true in both. The lane
sentence of a landed frame is `title::landed`, which puts a refused frame first as "this page could not be drawn:
<first line>", said once on standard error when it changes, as the other lane sentences are (ADR 1466).

Nothing is added to the launch path: the no-device note is read from the surface already chosen, and `bring_up.rs`
is unchanged, so `launch_path` was not rerun.

## Consequences

`quorra-confined`'s `retitle` takes the same rule from its `Presentation::Software`; its four fallbacks still say
their reason on standard error, and the title says the state. Its other differences are review 2394's U08.

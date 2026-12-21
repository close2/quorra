# 9263 — A refusal or failure a person caused in the GTK window is said there

Session 3133. Status: **accepted, built** (`viewer-gtk`'s `controls.rs`: `FieldChange::Said`,
`chooser_answered`; `host/tabs.rs`; `tree.rs`: `Preview`, `ask_again`; `host/panels.rs`; `viewer-host`'s
`policy.rs`: `open_uri_telling`, `start_program`; `policy/launched.rs`: `hand_over_telling`;
`policy/media/calls.rs`: `PortalCalls::told`; `native_window.rs`). Context: ADR 3219, ADR 1303; review
2393, H05, H07, H12, H13; trap 5.

## The question

Four sentences existed in the GTK window and reached only standard error, which no desktop launch
shows: a check box or radio click the field refused, a link or launched file `xdg-open` failed to
open, a file chooser that failed or answered a remote file, and an attachment preview the host was
too busy to draw. Where does each go?

## The decision

- **A refused click is a `FieldChange::Said`** through the sink the control already has, and the
  window says it (`viewer-qt` says the same note in its window).
- **The handler's exit comes back through `Told`**, the channel the media portal's calls use (ADR
  3219): `PortalCalls::told` hands it out, `start_handler` counts the call out, its waiting thread
  sends the failure, and the window's answers timer says it. `open_uri` and `hand_over` keep their
  signatures and say on the terminal where no window gave a `Told`.
- **A chooser's answer is three answers** (`chooser_answered`): GTK's `Dismissed` and `Cancelled`
  say nothing; `Failed` and a file with no local path are said. Both choosers use it.
- **A busy host answers `Preview::Busy`**, and `tree` asks again at `pages::wait_before`'s waits —
  the idle queue, then doubling to a second — and puts the picture in place of the icon. The image is
  held weakly, so a row that is gone is not asked for again.

## Cost

The handler's failure arrives after the window has said the link was opened; it is a second sentence,
not a retraction, because the handler's exit is later than the hand-off and may never come.

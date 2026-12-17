# 8365 — A page a scroll, zoom or resize uncovers is read off the loop thread

Session 3020. Status: **accepted**, built in `crates/viewer-core/src/viewer/anticipation.rs` (`set_up_the_read`,
`Viewer::read_out`), `crates/viewer-host/src/loading.rs` (`uncovers`, `may_turn`) and the two `turn`s that read them
(`viewer-host` `native_window.rs`, `viewer-ui` `quorra/dispatch.rs`). Answers the remainder of review 2394's U04 that
ADR 8342 left. Tests: `viewer-core` `viewer::tests::a_scroll_that_uncovers_an_unread_page_hands_its_read_out`, `viewer-host`
`loading::tests::a_scroll_a_zoom_and_a_resize_may_uncover_a_page_to_read_out`.

## Context

ADR 8342 took every command that follows a destination off the event-loop thread. A scroll, a zoom or a resize does not
move the page the view stands at, yet under Table 29's continuous arrangements it can bring an unread page onto the
screen beside a read one, and `Viewer::read_out` handed out only the page the view stands at, which was read. The new
page was then read inside `Viewer::handle`'s settle, and the window answered nothing for the length of the read.

## Decision

`read_out` (only `read_out`: `anticipating`, page one's, is unchanged) hands out the arrangement's unread pages where the
page the view stands at is already interpreted: the first unread page in page order is the read foretold and drawn
beside, the rest follow it, as a two-page turn's do (ADR 2360). The same refusals stand: nothing unread, or an unread
page holding §12.5.3's replacement (a re-read after a zoom, say), and the host reads in place as before.

`loading::uncovers` names `Scroll`, `Zoom` and `Resize`, and `may_turn` includes them. A window's `turn` handles one
with its read left to it and hands the read out where `read_out` has one; where it has none and the command did not
turn the page, it ends at once with `read_the_rest`, as `handle` would have.

## Consequences

- A scroll, zoom or resize that comes while a read is out now waits behind it, in order, as a link has since ADR 8342
  and a key's turn since ADR 2344: the view moves when the read ends, while the window goes on painting and answering.
  Before, such a command moved the view at once but read any page it uncovered on the loop thread, and the window froze
  for that read instead.
- A zoom that leaves a page holding a replacement is still re-read on the loop thread; that read is
  `crate::open::interpret`'s, not the first read, and is not handed out.
- The launch path's own `Resize` is the program's `handle`, not a window's `turn` (`launch_path`'s child), so no
  counted row moves; in `quorra`, the first `Resize` of a continuous arrangement now reads a second page off the thread.

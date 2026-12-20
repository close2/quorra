# 3111 — The confined winit window asks its worker off the loop

2026-12-20, `pdf-viewer-lane3`, branch `round-3111` stacked on `round-3107` (`9fb55d040`, on `main`
`bc16cdb7d`). ADR 9086 (9087 to 9093 unused); no question. Lane 3, `doc/todo/76` row 9's next item.

- **Errands** (`quorra-confined`'s `exchange.rs`): `Host::start` hands the worker to a thread with
  everything one act needs — a command with `Query::Frame` and `Query::View` behind it, a Tab's
  `Query::Focus` and `Query::Fields`, a keystroke's value read and `Edit::SetField` sent in one
  errand, §12.9's `Query::Measure` — and returns to the loop at once; `send` no longer waits up to
  `WARN`. The thread wakes the loop with winit's user event, `Woken::Answered(serial)`; the serial
  keeps a late wake from joining the next errand. Events, frame and view are handled in their old
  order, and a frame whose command's events sent another command is left to that command.
  `read_ahead` and `route` stay on the loop: the worker answers both without reading a page.
- **Found**: the frame's pricing took the instant `tell_the_worker_it_rests` keys on, so the worker
  was never told the loop rests (ADR 4244). The price is now taken on the thread and the instant
  stays.
- **Measured** (ISO 32000-2's PDF, `--cpu`, ten Right keys under Xvfb, key's `-> GoTo` to `frame:`,
  two interleaved runs each): before median 22.0 / 23.0 ms (max 65 / 575), after 11.0 / 6.0 ms
  (max 33 / 9); the loop's thread was inside that interval before and is inside none of it now.
  Most of the gain is the read-ahead the rest now asks for.
- **Tests, with a real worker**: a page turn returns with the worker out, a late wake takes nothing
  in, and the wake takes the turn's events and view (a restart goes back to page 2); Escape while a
  turn is out drops its answer; a Tab's focus is held behind the move and asked as its own errand.
- **Not taken**: item 2, the confined winit window's print (Ctrl+P, the panel's card, the hold,
  `PressPrint::start_crossed`) — left for a round of its own; row 9 now names it as what is left.
- **Docs**: row 9 and `state-of-play`'s confined paragraph rewritten as what is. No clause touched;
  the ledger is unchanged. **Teaching**: re-read whole the form walk's stage 2 after `typing.rs`
  changed; it now says the confined window reads and sends a field's value as one errand; stamped.

**Gates.** `final.sh` on the final source over `viewer-ui` (no reverse dependency): fmt 0, clippy
0, bins 0, Windows lint 0, nextest 0 (209 of 209; audit-diff failed 0, expected 0), rustdoc 0,
conformance 0 without `records` (562 of 562); fuzz not run, no public type changed; the two stamps
are equal. A first run failed rustdoc (an unresolved `Query::View` link) and conformance (the ADR
named a scratch path); both were fixed and the whole script run again. Then `records` alone, on
this paragraph: exit 0.

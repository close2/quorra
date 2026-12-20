# 9086 — The confined winit window asks its worker off the loop

Session 3111. Status: **accepted, built** (`viewer-ui`'s `bin/quorra-confined/exchange.rs`: `Answer`,
`Commanded`, `Shown`, `Woken`, `Host::start`, `Host::woken`; `frames.rs`: `Host::take_frame`;
`typing.rs`: `Host::type_into`, `Host::focused`, `Host::measured`). `doc/todo/76` row 9's first
remaining item. Context: ADRs 1811, 1827, 2017, 4244, 0737; `CLAUDE.md` principle 2.

## The question

`quorra-confined` already sent each command on a thread of its own (ADR 1827), but it waited for the
thread up to `viewer_host::drawing::WARN` inside `send`, and then asked `Query::Frame` and
`Query::View` on the loop's own thread. A Tab's `Query::Focus` and `Query::Fields`, a keystroke's
`Query::Fields` and §12.9's `Query::Measure` were asked there too. A page's interpretation could
therefore hold a frame for up to a second, and a print page's interpretation (row 9's next item)
would hold every frame for as long as it took. Which of the window's requests leave the loop, how
does the loop learn the answer, and what keeps the order of what it does with them?

## The decision

1. **An errand is the unit, not a command.** `Host::start` hands the worker to a thread with a
   closure that performs everything one act needs in a row, and the thread answers an `Answer`: a
   command with the frame and the view asked behind it (`Commanded`, `Shown`); a Tab's focus and the
   fields; a keystroke's value read, the keystroke applied and `Edit::SetField` sent, which keeps the
   read and the write with no command between them; a measured path. The loop never waits for it.
2. **The thread wakes the loop with winit's user event** (`Woken::Answered(serial)`). The wake
   comes from inside the thread just before it returns, so joining it on the wake waits only for the
   return. The serial tells the wake of the errand out now from a late wake for one already taken
   in on a tick, which would otherwise join the next errand and block the loop on it. The tick at
   `viewer_host::loading::TICK` stays for the title's bar past `WARN` and for a test host, which has
   no event loop.
3. **The answer is handled where and in the order it was.** A command's events, then the frame,
   then the view; a frame whose command's events sent another command is not taken, since that
   command brings its own (the loop asked for the frame only after that command at the commit
   before this one). The route's price is taken on the thread, from the sending to the frame's
   arrival, so the loop's own turn is not in it (ADR 2017).
4. **Two requests stay on the loop**: `Confined::read_ahead` (ADR 4244) and `Confined::route` (ADR
   1831). The worker answers both from what it holds without interpreting a page.
5. **The rest is told again.** The frame's pricing used to `take` the instant the rest is told
   against, so after every frame `tell_the_worker_it_rests` found nothing sent and the worker was
   never told to read the next page ahead. The price is the thread's now and the instant stays.

## Measured

`ISO_32000-2_sponsored_EC3.pdf`, `--cpu`, ten Right keys 1.2 s apart under Xvfb, from the trace's
`-> GoTo(Next)` to its `frame:` line, two runs each, interleaved, the worker named by `PDF_VIEW_WORKER`:
before median 22.0 and 23.0 ms (maximum 65 and 575 ms), after 11.0 and 6.0 ms (maximum 33 and 9 ms).
Before, the loop's thread was inside that whole interval; after, it is inside none of it. Most of
the gain is point 5: the next page was read ahead while the loop rested.

## Cost

A key pressed while an errand is out is held (ADR 1827's rule), and every command now goes out, so
keys that came in a row are released one per answer rather than inside one turn. A thread is
spawned per errand, which costs tens of microseconds beside a crossing of milliseconds.

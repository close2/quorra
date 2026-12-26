# 10246 — A read ahead runs on while its page is wanted, and follows the scroll

Status: accepted. Session 3335. The owner's `doc/questions/A2806` on finding 3303-P04. Amends ADR 4227's *Only when
idle* and *Cancelled on any command*; its other conditions stand. ADR 10247 is the page the scroll reaches first.

Code: `crates/viewer-core/src/viewer/read_ahead.rs` (`spares_the_read`, `still_wanted`, `wanted_ahead`, `Moves`),
`open.rs` (`Travel`), `open/kept.rs` (`no_room_for`), `crates/viewer-ui/src/bin/quorra/dispatch.rs` (`read_ahead`),
`crates/viewer-host/src/native_window.rs`, `crates/viewer-ffi/src/window.rs`, `crates/viewer-confined/src/worker.rs`.

## Context

A scroll is a run of commands with no rest between them. Every one cancelled the read ahead and none began it, so the
page was read at the tick that uncovered it.

**Measured first, on the base**: `tests/scroll_reads_ahead.rs` scrolls down twelve pages in 90 ticks, a read lasting four
of them, and counts the ticks that find the page they uncover unread. It asked for a read after every tick, and counted
11 of 11 page boundaries. No clock takes part: the script says at which tick a read ends. The figure is held at none.

## Decision

**One table over every command** (`spares_the_read`) says which may let the read run. It has no catch-all arm, so a
new command does not compile until it is placed, and the table's comment asks for *cancels* where there is a doubt. A
command that moves the view, points, selects, copies, moves the focus, states the keys held, passes time or answers a
frame may spare the read. An edit, a layer, a restriction, a setting that changes marks, a script's answer, a close, a
save, a print or a search cancels it before the command is carried out.

**What the command did is looked at afterwards** (`still_wanted`): the same document in front, the same file, the same
ink, the same magnification, and the page still one the reader comes to next. What a click or a link comes to is not
known before, so a jump elsewhere, a turned box and a script's change of ink are all found here.

**The page is the one in the direction of travel.** After a scroll up a continuous arrangement it is the page above the
first on the screen, and otherwise the page below the last. Where the page above was left and is kept, there is nothing
to read that way and the page below stays wanted, as A1203 has it. A turn, a jump, a zoom or another arrangement ends
the scroll.

**It begins beside the scroll.** `quorra` asks in each turn of its loop while frames are owed to a scroll. The GTK and Qt
windows ask at the end of each pump, as they did. The C interface asks before each call returns while the view scrolls.
The confined worker begins the read itself once a scroll is answered, from the first time its host said it rested.

**The once-a-frame limit is gone from the hosts.** It kept a cancelled read from being begun again at once, which is now
what is wanted. What it also hid is stated where it belongs: a page that found no room in the budget is not read again
until a page kept has gone.

A1203's bounds are as they were: one page, one thread, inside the memo's budget, nothing before the first frame, nothing
evicted from the memo.

## What it costs

- One core works beside a scroll. The owner weighed that in A2806.
- Somebody who jumps into a document and turns round there has the page read ahead on one side let go for the other.
- A zoom cancels the read even where no mark of the page depends on the size, because that is known only once it is read.
- A search cancels it: it reads pages itself, on the same cores.
- `quorra-gtk --confined` asks for no read ahead and still has none.
